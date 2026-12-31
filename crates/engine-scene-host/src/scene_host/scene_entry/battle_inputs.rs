//! Battle-side inputs a scene entry seeds on the host: the battle SFX bank, the monster archive,
//! the tutorial script, the move-power table, the cast effect pool, party battle forms,
//! swing costs, monster action clips and the auto-combo inputs.

use super::*;

/// The level-up jingle's bank, `sound_data2`.
const REWARD_BANK_PROT_ENTRY: u32 = 889;

/// The bytes of the VAG bodies of the VAB stream whose header chunk opens at
/// `at`: the sum `SsVabOpenHead` keeps for the transfer, off the header's own
/// size table.
fn body_bytes_at(buf: &[u8], at: usize) -> Option<u32> {
    let head = psx_vab::parse(buf, at + 4).ok()?;
    Some(head.vag_samples.iter().map(|s| s.size as u32).sum())
}

/// [`body_bytes_at`] of every bank, `0` where one does not read as a VAB.
fn bank_body_bytes(buf: &[u8]) -> Vec<u32> {
    use legaia_container_formats::vab_multi_bank as vmb;
    let banks = vmb::bank_sector_counts(buf).map_or(0, |c| c.len());
    (0..banks as u32)
        .map(|i| {
            vmb::bank_read(buf, i)
                .and_then(|r| body_bytes_at(buf, r.start_sector as usize * 0x800))
                .unwrap_or(0)
        })
        .collect()
}

impl SceneHost {
    /// Copy the battle runtime SFX bank `bse.dat` (PROT 888) onto the world -
    /// battle init `FUN_800513F0` -> `FUN_8001FA88`, which reloads it into the
    /// current-bundle slot on every battle (so a fresh copy also discards the
    /// last battle's `+4` category writes). Read once per host.
    ///
    /// REF: FUN_8001FA88
    pub(super) fn install_battle_sfx_bank(&mut self) {
        if self.bse_bank_cache.is_none() {
            let bytes = match self.index.entry_bytes(BSE_BANK_PROT_ENTRY) {
                Ok(b) if legaia_container_formats::bse_bank::detect(&b).is_some() => b.to_vec(),
                Ok(_) => {
                    eprintln!("[scene] PROT {BSE_BANK_PROT_ENTRY} is not a bse bank");
                    Vec::new()
                }
                Err(err) => {
                    eprintln!("[scene] bse.dat (PROT {BSE_BANK_PROT_ENTRY}) load skipped: {err:#}");
                    Vec::new()
                }
            };
            self.bse_bank_cache = Some(Arc::new(bytes));
        }
        if let Some(bank) = self.bse_bank_cache.as_ref().filter(|b| !b.is_empty()) {
            let bank = Arc::clone(bank);
            self.world.install_battle_sfx_bank(&bank);
        }
        // `monster.snd`'s index table, whose bank spans are the lengths of the
        // reads the results sequencer waits on (the hero's voice clip).
        if self.world.tables.monster_snd_index.is_none() {
            use legaia_container_formats::vab_multi_bank as vmb;
            // The boot image's copy: the head's first `0x400` bytes, once
            // the table reads as one.
            let entry = self
                .index
                .entry_bytes(vmb::MONSTER_SND_PROT_INDEX as u32)
                .ok()
                .filter(|b| vmb::bank_sector_counts(b).is_some());
            self.world.tables.monster_snd_index = entry
                .as_ref()
                .map(|b| Arc::from(&b[..b.len().min(vmb::RESIDENT_INDEX_LEN)]));
            // What each clip's install, and the reward bank's, sends to the
            // SPU: the waits of the results sequencer's two heavy passes.
            self.world.tables.monster_snd_bodies =
                entry.as_ref().map(|b| bank_body_bytes(b).into());
            self.world.tables.reward_bank_body = self
                .index
                .entry_bytes(REWARD_BANK_PROT_ENTRY)
                .ok()
                .and_then(|b| body_bytes_at(&b, 0));
        }
        // Where the teardown staging finds the scene's pack.
        self.world.tables.scene_lba = self
            .index
            .block_range_extraction(&self.world.active_scene_label)
            .and_then(|(start, _)| self.entry_place(start))
            .map(|(lba, _)| lba);
    }

    /// Merge the retail monsters an active expansion pack's fights seat from
    /// the monster archive into the catalog, and load the battle inputs a
    /// fight needs, so a pack fight resolves real stats in any scene - one
    /// whose MAN carries no encounters too. Scene entry calls it after its
    /// own merge; a host that activates a pack mid-scene calls it once
    /// itself. A no-op with no pack.
    pub fn merge_expansion_monsters(&mut self) {
        let ids = self.world.expansion_base_monster_ids();
        if ids.is_empty() {
            return;
        }
        let Some(archive) = self.monster_archive_bytes() else {
            return;
        };
        let cat =
            legaia_engine_battle::monster_catalog::catalog_from_monster_archive(&archive, &ids);
        for def in cat.by_id.into_values() {
            self.world.tables.monster_catalog.insert(def);
        }
        self.world.install_expansion_formations();
        self.ensure_move_power_table();
        self.ensure_cast_effect_pool();
        self.refresh_battle_swing_costs();
        self.refresh_battle_auto_combo_inputs();
    }

    /// Lazily load + cache the monster stat archive (PROT 867, extended
    /// footprint - the archive lives in the entry's trailing-gap sectors,
    /// not the small indexed payload, so `entry_bytes` would truncate it).
    /// Returns `None` if the entry can't be read.
    pub(crate) fn monster_archive_bytes(&mut self) -> Option<Arc<Vec<u8>>> {
        if self.monster_archive_cache.is_none() {
            match self.index.entry_bytes(MONSTER_ARCHIVE_PROT_ENTRY) {
                Ok(b) => self.monster_archive_cache = Some(b),
                Err(err) => {
                    eprintln!(
                        "[scene] monster archive (PROT {MONSTER_ARCHIVE_PROT_ENTRY}) load skipped: {err:#}"
                    );
                    return None;
                }
            }
        }
        self.monster_archive_cache.clone()
    }

    /// Seat every player cast's summon-body stats from its own `summon.dat`
    /// actor record (extraction PROT 893) onto
    /// [`legaia_engine_core::world::DiscTables::summon_creatures`]: over the archive twin's
    /// stats where one is installed, as a record-only body where none is (the
    /// flutes and the big summons).
    ///
    /// REF: FUN_801F19EC (`FUN_80054CB0(record, 4)` at `0x801F1D1C`)
    pub(super) fn install_summon_cast_records(&mut self) {
        use legaia_actor_formats::summon_readef as sr;
        use legaia_engine_battle::monster_catalog as mc;
        let Ok(summon_dat) = self.index.entry_bytes(u32::from(sr::SUMMON_PROT_INDEX)) else {
            return;
        };
        for spell_id in sr::PLAYER_CAST_IDS {
            let Ok(head) = sr::cast_record_stats(&summon_dat, spell_id) else {
                continue;
            };
            let creatures = &mut self.world.tables.summon_creatures;
            if let Some(def) = creatures.get_mut(&spell_id) {
                mc::apply_cast_record(def, &head);
            } else {
                let name = sr::parse_cast(&summon_dat, spell_id)
                    .ok()
                    .and_then(|c| c.attack_name)
                    .unwrap_or_default();
                creatures.insert(spell_id, mc::monster_def_from_cast_record(name, &head));
            }
        }
    }

    /// Install the sparring-tutorial prompt corpus onto the world from PROT
    /// entry 0967 (the battle-stage slot-B overlay), once per host.
    ///
    /// This is text only - it installs no arming. Whether the tutorial runs is
    /// decided by the disc, at battle entry, from the system-flag arm
    /// ([`legaia_engine_battle::battle_tutorial::TUTORIAL_ARM_FLAG`]). Loading it here rather
    /// than in a host is what keeps the two hosts on one model: neither has to
    /// know the tutorial exists, and a host that forgot to read the corpus
    /// used to be a host that could never show a prompt.
    ///
    /// A read/parse failure leaves an empty corpus, which arms normally and
    /// resolves no box text, so a partial disc still plays the fight.
    pub(super) fn ensure_battle_tutorial_script(&mut self) {
        if self.battle_tutorial_loaded {
            return;
        }
        self.battle_tutorial_loaded = true;
        let script = crate::disc_readers::battle_tutorial::script_from_prot(&self.index);
        if script.is_empty() {
            eprintln!(
                "[scene] sparring-tutorial prompts (PROT {}) unreadable - the fight runs \
                 without its boxes",
                legaia_engine_battle::battle_tutorial::OVERLAY_967_PROT_INDEX
            );
        }
        self.world.battle.set_battle_tutorial_script(script);
    }

    /// Install the name-entry screen's prompts from the field overlay's
    /// pointer table (PROT 0897,
    /// [`legaia_ui_formats::name_entry_prompts`]) once a read succeeds. A
    /// failed read leaves [`legaia_engine_core::world::DiscTables::name_entry_prompts`]
    /// `None`, where the screen draws the port's English.
    pub(super) fn ensure_name_entry_prompts(&mut self) {
        use legaia_ui_formats::name_entry_prompts as nep;
        if self.world.tables.name_entry_prompts.is_some() {
            return;
        }
        if let Ok(bytes) = self.index.entry_bytes(nep::FIELD_OVERLAY_PROT_INDEX as u32) {
            self.world.tables.name_entry_prompts = Some(nep::NameEntryPrompts::from_field_overlay(
                &bytes,
                nep::FIELD_OVERLAY_BASE_VA,
            ));
        }
        // The letter grid and its labels, found by content in the overlay
        // as the disc holds it; and, on a mapped PAL build, the menu face's
        // advance table from the executable view's own copy.
        if let Ok(own) = self
            .index
            .entry_bytes_own(nep::FIELD_OVERLAY_PROT_INDEX as u32)
        {
            self.world.tables.name_entry_grid =
                legaia_ui_formats::name_entry_grid::NameEntryGrid::from_field_overlay(&own);
        }
        let map = self
            .index
            .disc_version()
            .and_then(legaia_prot::build_map::BuildMap::for_version);
        if let (Some(map), Some(scus)) = (map, self.world.tables.scus.as_deref()) {
            self.world.tables.menu_glyph_widths = map
                // The NA advance table (`legaia_font::WIDTH_TABLE_VA`).
                .own_copy_va(0x8007_3F1C)
                .and_then(|va| va.checked_sub(legaia_prot::build_map::EXE_LOAD_VA))
                .map(|off| off as usize + legaia_prot::build_map::EXE_HEADER)
                .and_then(|at| scus.get(at..at + 256)?.try_into().ok());
        }
    }

    /// Install the battle-action move-power table onto the world from PROT
    /// entry 0898 (the battle-action overlay), once per host. The monster
    /// special-attack damage path reads it to roll faithful per-move damage;
    /// a read/parse failure leaves [`legaia_engine_core::world::DiscTables::move_power`] `None`
    /// (the placeholder damage path stays active) and is not retried.
    pub(super) fn ensure_move_power_table(&mut self) {
        if self.move_power_loaded {
            return;
        }
        self.move_power_loaded = true;
        let entry = legaia_engine_battle::move_power::BATTLE_ACTION_OVERLAY_PROT_ENTRY;
        match self.index.entry_bytes(entry) {
            Ok(bytes) => {
                if let Some(cat) =
                    legaia_engine_battle::move_power::MovePowerCatalog::from_overlay_0898(&bytes)
                {
                    self.world.tables.move_power = Some(cat);
                    // Retain the overlay so the move-FX render path can read the
                    // 0x801f6324 prototype records' move-VM bytecode.
                    self.world.tables.move_power_overlay =
                        Some(std::sync::Arc::from(bytes.as_slice()));
                } else {
                    eprintln!(
                        "[scene] move-power table (PROT {entry}) parse failed - placeholder damage stays active"
                    );
                }
                // The element-affinity matrix + per-character element table are
                // sibling static data in the same overlay, so parse them from the
                // same bytes. A failure leaves the neutral 100% multiplier active.
                if let Some(aff) = legaia_game_tables::element_affinity::parse(&bytes) {
                    self.world.tables.element_affinity = Some(aff);
                } else {
                    eprintln!(
                        "[scene] element-affinity tables (PROT {entry}) parse failed - neutral affinity stays active"
                    );
                }
                // The battle camera's per-character height table (0x801F4D2C)
                // is sibling static data in the same overlay. A failure leaves
                // the camera on its single traced fallback height.
                if let Some(heights) = legaia_game_tables::battle_camera_table::parse(&bytes) {
                    self.world.tables.battle_camera_heights = Some(heights);
                } else {
                    eprintln!(
                        "[scene] battle-camera height table (PROT {entry}) parse failed - fallback height stays active"
                    );
                }
                // The Seru-absorb banner's caption pieces (0x801F4DFC /
                // 0x801F4C28) are sibling rodata in the same overlay.
                self.world.tables.absorb_caption =
                    legaia_game_tables::absorb_caption::parse(&bytes);
                // The loss window's text (0x801F4C78 / 0x801F4C94) is sibling
                // rodata in the same overlay.
                self.world.tables.defeat_text =
                    legaia_engine_battle_vm::battle_party_panel::DefeatText::parse(&bytes);
                // The victory report's pieces (0x801F4C2C / 0x801F4C38) sit
                // beside them.
                self.world.tables.victory_text =
                    legaia_engine_battle_vm::battle_party_panel::VictoryText::parse(&bytes);
                // ...and so do the run band's two outcome lines (0x801F4CAC /
                // 0x801F4CC4).
                self.world.tables.escape_text =
                    legaia_engine_battle_vm::battle_party_panel::EscapeText::parse(&bytes);
                // The innate art caps (0x801F686C) gate the learn-on-use insert.
                self.world.tables.art_innate_caps =
                    legaia_game_tables::move_power::innate_art_caps(&bytes);
                // The Seru side-effect table (0x801F6870) is sibling static
                // data in the same overlay. A failure leaves the stager off,
                // so levelled Seru casts carry no secondary debuff.
                if let Some(side) =
                    legaia_game_tables::seru_side_effect::SeruSideEffectTable::parse(&bytes)
                {
                    self.world.tables.seru_side_effects = Some(side);
                } else {
                    eprintln!(
                        "[scene] Seru side-effect table (PROT {entry}) parse failed - levelled casts stage no debuff"
                    );
                }
            }
            Err(err) => {
                eprintln!("[scene] battle-action overlay (PROT {entry}) load skipped: {err:#}");
            }
        }
    }

    /// Install the **cast-effect pool** onto the world - the DATA half of the
    /// slot-B cast-module band (PROT 0903..0966), once per host.
    ///
    /// Retail streams one of these 64 entries per cast, at the cast; the port
    /// reads all 64 once instead, because the band is small static data and the
    /// alternative is a disc read inside a battle frame. A cast then resolves
    /// its module through PROT 0898's own dispatch arithmetic
    /// (`legaia_engine_battle_vm::battle_cast_dispatch`) and stages that module's
    /// spawn records ([`legaia_engine_core::world::World::spawn_cast_module_fx`]).
    ///
    /// Entries that fail to read are skipped rather than aborting the install -
    /// a cast whose module is missing simply stages no records, which is the
    /// disc-free behaviour. `see docs/subsystems/cast-module.md`.
    pub(super) fn ensure_cast_effect_pool(&mut self) {
        use legaia_overlay_images::cast_effect_pool::{
            CAST_MODULE_PROT_FIRST, CAST_MODULE_PROT_LAST, CastEffectPool,
        };
        if self.cast_effect_pool_loaded {
            return;
        }
        self.cast_effect_pool_loaded = true;
        let images: Vec<(u32, Arc<Vec<u8>>)> = (CAST_MODULE_PROT_FIRST..=CAST_MODULE_PROT_LAST)
            .filter_map(|entry| Some((entry, self.index.entry_bytes(entry).ok()?)))
            .collect();
        // A process that opens many hosts over one disc (the soak harness,
        // the retail comparison, the ladder's reloads) parses the same 64
        // images every time; the pool is a pure function of them and shared
        // read-only, so the last band's parse is reused when every byte
        // matches.
        type Band = Vec<(u32, Arc<Vec<u8>>)>;
        static LAST: std::sync::Mutex<Option<(Band, Arc<CastEffectPool>)>> =
            std::sync::Mutex::new(None);
        let cached = LAST.lock().ok().and_then(|last| {
            last.as_ref()
                .filter(|(k, _)| *k == images)
                .map(|(_, p)| p.clone())
        });
        let pool = cached.unwrap_or_else(|| {
            let mut pool = CastEffectPool::new();
            for (entry, bytes) in &images {
                pool.insert(*entry, bytes);
            }
            let pool = Arc::new(pool);
            if let Ok(mut last) = LAST.lock() {
                *last = Some((images, pool.clone()));
            }
            pool
        });
        if pool.is_empty() {
            eprintln!(
                "[scene] cast-effect pool (PROT {CAST_MODULE_PROT_FIRST}..{CAST_MODULE_PROT_LAST}) \
                 unreadable - casts stage no module records"
            );
            return;
        }
        self.world.install_cast_effect_pool(pool);
        // The evolved Cort's arrival and defeat modules, for the in-image
        // records their phases spawn (`World::install_stage_module_image`).
        for entry in [
            legaia_engine_core::world::ARRIVAL_MODULE_PROT,
            legaia_engine_core::world::TRANSITION_MODULE_PROT,
        ] {
            if let Ok(bytes) = self.index.entry_bytes(entry) {
                self.world
                    .install_stage_module_image(entry, std::sync::Arc::from(bytes.as_slice()));
            }
        }
        // The attack names the summon modules' caption arms print: each
        // player cast's `summon.dat` actor record `rec[0]` string.
        if let Ok(summon_dat) = self.index.entry_bytes(u32::from(
            legaia_actor_formats::summon_readef::SUMMON_PROT_INDEX,
        )) {
            let names: std::collections::BTreeMap<u8, String> =
                legaia_actor_formats::summon_readef::PLAYER_CAST_IDS
                    .filter_map(|id| {
                        let cast = legaia_actor_formats::summon_readef::parse_cast(&summon_dat, id)
                            .ok()?;
                        Some((id, cast.attack_name?))
                    })
                    .collect();
            self.world.tables.summon_attack_names = std::sync::Arc::new(names);
            self.world.tables.readef_dat = self
                .index
                .entry_bytes(u32::from(
                    legaia_actor_formats::summon_readef::READEF_PROT_INDEX,
                ))
                .ok()
                .map(|b| std::sync::Arc::from(b.as_slice()));
            self.world.tables.summon_dat = Some(std::sync::Arc::from(summon_dat.as_slice()));
        }
    }

    /// Re-read the party's per-equipment battle inputs - the swing costs and
    /// the Auto attack's pool-arm inputs - from the player battle files.
    ///
    /// Scene entry runs this, which is when retail selects the equipment
    /// sections. A card load whose save is applied **after** the scene entry
    /// (both hosts' resume order: enter, then hydrate) calls it once more,
    /// so the loaded equipment is what prices the arts input - retail's
    /// card load hydrates first and then loads the scene, so the sections it
    /// selects are the save's own.
    pub fn refresh_party_battle_inputs(&mut self) {
        self.refresh_battle_swing_costs();
        self.refresh_battle_auto_combo_inputs();
    }

    /// Refresh `legaia_engine_battle_loop::battle_state::BattleState::swing_costs` from the player
    /// battle files: for each roster character (Vahn / Noa / Gala = PROT
    /// 863 / 864 / 865), splice that character's *equipped* sections and
    /// read each swing record's `+0x74` AP cost
    /// (`legaia_actor_formats::battle_char_assembly::swing_command_costs`, slots
    /// `0xC..=0xF` = Left / Right / Down / Up). A slot whose section can't
    /// be resolved keeps the favored base `0x1E` - the disc-free
    /// behaviour.
    ///
    /// Runs at scene entry, since equipment can only change in the field -
    /// and that is when retail does it too: the player files stream, and
    /// the equipment sections are re-selected, on a scene load (world map
    /// or field entry), never on a battle start; a battle splices the
    /// sections already resident (read-watchpoint on the equipped-item
    /// bytes: the case-4 compare of `FUN_80052770` reads them across the
    /// scene load, the battle only touches them from the splice). The
    /// Muscle Dome reads the same bytes through the same function, which
    /// is what keeps the two input screens pricing a swing identically.
    ///
    /// REF: FUN_800557B8
    /// REF: FUN_80052770
    pub(super) fn refresh_battle_swing_costs(&mut self) {
        /// PROT entries of the three weapon-carrying player battle files.
        const PLAYER_FILE_PROT: [u32; 3] = [863, 864, 865];
        for (slot, &prot) in PLAYER_FILE_PROT.iter().enumerate() {
            if self.world.party.roster.members.get(slot).is_none() {
                continue;
            }
            // The assembler keys sections off the first five equipment
            // bytes (`+0x196..+0x19B`); the record carries eight. A worn
            // expansion pack item swings as its borrowed look.
            let s = self.world.member_look_equipment(slot);
            let equipped = [s[0], s[1], s[2], s[3], s[4]];
            let Ok(bytes) = self.index.entry_bytes(prot) else {
                continue;
            };
            let Some(pack) = legaia_actor_formats::battle_data_pack::detect(&bytes) else {
                continue;
            };
            let Ok(costs) = legaia_actor_formats::battle_char_assembly::swing_command_costs(
                &bytes, &pack, &equipped,
            ) else {
                continue;
            };
            for (i, c) in costs.iter().enumerate() {
                if let Some(c) = c {
                    // Sections 2 / 3 / 4 carry the Left / Right / Down swing
                    // (their `+0x04` record); a run's weapon specialty prices
                    // a family weapon's as the patcher rewrites that record.
                    let section = equipped.get(i + 2).copied().unwrap_or(0);
                    let c = self.world.run_arm_cost(slot, section).unwrap_or(*c);
                    self.world.battle.swing_costs[slot][i] = c as u16;
                }
            }
        }
    }

    /// Each member's first five equipment bytes, the key the pre-stage's
    /// section select reads.
    pub(super) fn prestage_equipment_key(&self) -> [[u8; 5]; 4] {
        std::array::from_fn(|id| {
            let s = self.world.member_look_equipment(id);
            [s[0], s[1], s[2], s[3], s[4]]
        })
    }

    /// Rebuild the pre-stage's read plan when a member's equipment changed
    /// since it was built. The loader selects a member's sections from the
    /// equipment as it stands when it walks that member's head (case `4` of
    /// `FUN_80052770` compares each record against the live roster bytes at
    /// `0x8008489E + (id - 1) * 0x414`), not as it stood at
    /// the field entry: a state seated past the entry, or an equip made in the
    /// scene, reads the sections the live equipment names. `nivora`'s Delilas
    /// intro reads Vahn's sections at `8192`, `8192` and `14336` bytes
    /// (`FUN_800559EC`'s size, a breakpoint film from
    /// `nivora_cutscene_delilas_intro`), which the plan the seed's entry built
    /// read as three of `8192`.
    pub(super) fn refresh_battle_prestage_plan(&mut self) {
        if !matches!(
            self.world.mode,
            legaia_engine_mode::mode::SceneMode::Field
                | legaia_engine_mode::mode::SceneMode::WorldMap
        ) {
            return;
        }
        let key = self.prestage_equipment_key();
        if key == self.prestage_plan_equipment {
            return;
        }
        self.prestage_plan_equipment = key;
        let plan = self.battle_prestage_plan();
        self.world.set_battle_prestage_plan(plan);
    }

    /// The battle pre-stage's read plan for this scene
    /// ([`legaia_engine_core::world::BattlePrestagePlan`]): the battle effect
    /// file's sectors (PROT 0979, `FUN_8003E360`) and, per roster id, the
    /// sectors of the five equipment sections the loader `FUN_80052770`
    /// selects from the member's `PLAYER<id + 1>` file (PROT 863..866) by
    /// its equipment (case 4, [`legaia_actor_formats::battle_char_assembly::select_sections`]),
    /// each read `FUN_800559EC(fd, buf, size)` (`size >> 11` sectors). A file
    /// that does not parse reads nothing.
    ///
    /// REF: FUN_80052770, FUN_8003E360
    pub(super) fn battle_prestage_plan(&self) -> legaia_engine_core::world::BattlePrestagePlan {
        const EFECT_PROT: u32 = 979;
        const PLAYER_FILE_PROT: [u32; 4] = [863, 864, 865, 866];
        let mut plan = legaia_engine_core::world::BattlePrestagePlan {
            efect_sectors: self
                .index
                .entry_bytes(EFECT_PROT)
                .map_or(8, |b| (b.len() >> 11).min(usize::from(u16::MAX)) as u16),
            sound_lbas: legaia_engine_core::world::SOUND_ENTRIES
                .map_while(|idx| self.entry_place(idx).map(|(lba, _)| lba))
                .collect(),
            ..Default::default()
        };
        for (id, &prot) in PLAYER_FILE_PROT.iter().enumerate() {
            let s = self.world.member_look_equipment(id);
            let equipped = [s[0], s[1], s[2], s[3], s[4]];
            let Ok(bytes) = self.index.entry_bytes(prot) else {
                continue;
            };
            let Some(pack) = legaia_actor_formats::battle_data_pack::detect(&bytes) else {
                continue;
            };
            let Ok(records) =
                legaia_actor_formats::battle_char_assembly::select_sections(&pack, &equipped)
            else {
                continue;
            };
            plan.sections[id] =
                Some(records.map(|r| (r.size >> 11).min(u32::from(u16::MAX)) as u16));
        }
        plan
    }

    /// Install every seated monster's archive-order action clips - the
    /// `+0x4C` entry table the battle action SM's tag lookups
    /// (`FUN_80050E2C`, `World::battle_monster_action_tags`) and the reaction
    /// family read - the tick a battle is up, for any monster that has none.
    ///
    /// Retail's battle loader stages them with the monster at battle load,
    /// independent of anything drawn. Each host used to install them from its
    /// own render build - the native window only after its GPU upload, past
    /// the first multi-tick loop - so a monster without a mesh, or a battle's
    /// first ticks, read no tag table. Positional, holes kept: a monster's
    /// staged anim ids are these indices.
    ///
    /// REF: FUN_80050E2C
    pub(super) fn install_battle_monster_action_clips(&mut self) {
        let pending: Vec<(usize, u16)> = self
            .world
            .actors
            .iter()
            .enumerate()
            .filter(|(_, a)| a.battle_action_clips.is_none())
            .filter_map(|(i, a)| a.battle_monster_id.map(|id| (i, id)))
            .collect();
        // Each monster's clip morphs, the table its entries' `+0x04` /
        // `+0x08` lane indices address (`FUN_800542C8` resolves them at load).
        let morph_pending: Vec<(usize, u16)> = self
            .world
            .actors
            .iter()
            .enumerate()
            .filter(|(_, a)| a.battle_clip_morphs.is_none())
            .filter_map(|(i, a)| a.battle_monster_id.map(|id| (i, id)))
            .collect();
        // Each monster body's polygon load, what one of its after-image
        // ghosts costs the frame (`World::battle_frame_load_cost`).
        let tris_pending: Vec<(usize, u16)> = self
            .world
            .actors
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                a.battle_monster_id
                    .map(|id| (i, id, a.battle_body_triangles))
            })
            .filter(|&(_, id, t)| t.is_none_or(|(tid, _)| tid != id))
            .map(|(i, id, _)| (i, id))
            .collect();
        if pending.is_empty() && morph_pending.is_empty() && tris_pending.is_empty() {
            return;
        }
        let Some(archive) = self.monster_archive_bytes() else {
            return;
        };
        for (slot, id) in tris_pending {
            let tris = legaia_actor_formats::monster_archive::mesh(&archive, id)
                .ok()
                .flatten()
                .and_then(|m| m.triangle_count())
                .unwrap_or(0);
            log::info!("battle body: monster {id:#04x} in slot {slot}, {tris} triangles");
            self.world.actors[slot].battle_body_triangles =
                Some((id, u16::try_from(tris).unwrap_or(u16::MAX)));
        }
        for (slot, id) in morph_pending {
            if let Ok(Some(table)) =
                legaia_actor_formats::monster_archive::clip_morph_table(&archive, id)
            {
                self.world
                    .set_actor_battle_clip_morphs(slot, Arc::new(table));
            }
        }
        // Where the battle heap puts each block, from the seated party, the
        // formation's ids and the blocks' sizes - which decides what a
        // four-slot event list reads (`FUN_800542C8` allocation order).
        let bases = if pending.is_empty() {
            Default::default()
        } else {
            let ids: Vec<u16> = self
                .world
                .actors
                .iter()
                .filter_map(|a| a.battle_monster_id)
                .collect();
            legaia_actor_formats::monster_archive::monster_block_bases(
                usize::from(self.world.party.party_count),
                &ids,
                |id| {
                    legaia_actor_formats::monster_archive::decode_block(&archive, id)
                        .ok()
                        .flatten()
                        .and_then(|b| legaia_actor_formats::monster_archive::block_heap_bytes(&b))
                },
            )
        };
        for (slot, id) in pending {
            if let Ok(Some(clips)) =
                legaia_actor_formats::monster_archive::animations_by_entry(&archive, id)
                && clips.iter().any(Option::is_some)
            {
                self.world
                    .set_actor_battle_action_clips(slot, Arc::new(clips));
                if let Some(&base) = bases.get(&id)
                    && let Ok(Some(block)) =
                        legaia_actor_formats::monster_archive::decode_block(&archive, id)
                {
                    let beats =
                        legaia_actor_formats::monster_archive::four_slot_beats(&block, base);
                    self.world
                        .set_actor_battle_four_slot_beats(slot, Arc::new(beats));
                }
            }
            // ...and its idle loop, the clip the loader seats the monster
            // on. The play hosts installed it from their render build
            // (`World::install_monster_battle_form`), so a headless session's
            // monster stood clip-less until the SM first posed it: its first
            // walk began from another cursor, came into range a tick away
            // from the window's, and the two runs of one fight diverged
            // (`battle_gaza2_park_0x19_target_vahn`'s capture child never
            // reached the phase its headless replay did).
            let unposed = self
                .world
                .actors
                .get(slot)
                .is_some_and(|a| a.battle_animation.is_none());
            if unposed
                && let Ok(Some(idle)) =
                    legaia_actor_formats::monster_archive::idle_animation(&archive, id)
                && let Some(player) =
                    legaia_engine_battle::battle_anim::MonsterAnimPlayer::new(&idle)
            {
                self.world.set_actor_battle_animation(slot, player);
            }
            // The loader's idle: clip 0 at the phase battle setup drew, which
            // the action SM's idle requests then keep playing.
            self.world.seat_battle_setup_idle(slot);
        }
    }

    /// Build and install the party's battle forms for the fight in progress,
    /// once per `legaia_engine_battle_loop::battle_state::BattleState::entry_serial`: each member's
    /// idle and action clips (the swings the hit events are paced by), art
    /// bank and art records (what the arts input tokenizes) - see
    /// [`legaia_engine_core::battle_party_form::install_party_battle_forms`].
    ///
    /// Retail's battle loader assembles the party with the fight, whether or
    /// not anything draws it. [`Self::tick`] runs this the tick a battle is
    /// up, so every session gets it - the play hosts and headless drivers
    /// alike; a host that enters a battle outside a tick (a debug
    /// `World::enter_battle`) calls it before it builds its render. A no-op
    /// outside battle and on a repeat call within the same fight.
    ///
    /// REF: FUN_800513F0
    pub fn ensure_battle_party_forms(&mut self) {
        if !matches!(self.world.mode, legaia_engine_mode::mode::SceneMode::Battle) {
            return;
        }
        let serial = self.world.battle.entry_serial;
        if self
            .battle_party_forms
            .as_ref()
            .is_some_and(|f| f.battle_serial == serial)
        {
            return;
        }
        self.party_form_memo.verify = self.world.toggles.battle_memo_verify;
        let forms = legaia_engine_core::battle_party_form::install_party_battle_forms_memo(
            &self.index,
            &mut self.world,
            &mut self.party_form_memo,
        );
        self.battle_party_forms = Some(forms);
    }

    /// One step of what the coming `Field -> Battle` edge will want off the
    /// disc, for a host to run across the encounter transition's frames, so
    /// the edge's frame finds it ready: the entries the edge reads, each
    /// member's battle form, the fight's stage. `false` once `step` is past
    /// the last. Fills the index cache and the memos and writes nothing else;
    /// a key the edge then reads differently is a miss and builds as it would
    /// have.
    pub fn prewarm_battle_edge(&mut self, step: usize) -> bool {
        use legaia_engine_core::battle_party_form::{ProtFormDisc, party_form_key};
        let party = usize::from(self.world.party.party_count).min(3);
        self.party_form_memo.verify = self.world.toggles.battle_memo_verify;
        match step {
            0 => {
                for entry in [
                    MONSTER_ARCHIVE_PROT_ENTRY,
                    legaia_container_formats::vab_multi_bank::MONSTER_SND_PROT_INDEX as u32,
                    u32::from(legaia_actor_formats::summon_readef::READEF_PROT_INDEX),
                ] {
                    let _ = self.index.entry_bytes(entry);
                }
                self.party_form_memo.sources(&ProtFormDisc(&self.index));
            }
            s if s <= party => {
                let disc = ProtFormDisc(&self.index);
                if let Some(sources) = self.party_form_memo.sources(&disc) {
                    let key = party_form_key(&self.world, s - 1);
                    self.party_form_memo.prepare(&disc, &sources, key);
                }
            }
            s if s == party + 1 => {
                let _ = self.battle_stage_resources();
            }
            _ => return false,
        }
        true
    }

    /// The fight in progress's party battle forms, for a renderer: meshes,
    /// rest poses, face tracks and the VRAM writes to replay into its battle
    /// VRAM. `None` outside battle or before
    /// [`Self::ensure_battle_party_forms`] ran for this fight.
    pub fn battle_party_forms(
        &self,
    ) -> Option<&legaia_engine_battle::battle_party_form::BattlePartyForms> {
        self.battle_party_forms
            .as_ref()
            .filter(|f| f.battle_serial == self.world.battle.entry_serial)
    }

    /// Refresh the **Auto** attack's disc inputs
    /// (`legaia_engine_battle_loop::auto_combo::AutoComboState`): per roster character, the four
    /// direction commands' leading entry bytes (the pool arm's weight input)
    /// and the raw art-animation bank records (the insertion tail's walk),
    /// plus the four status-guard masks in the battle overlay
    /// (`0x801F672C`, PROT 0898). Same files and same moment as
    /// [`Self::refresh_battle_swing_costs`]; anything that fails to resolve
    /// is left as it was, which a disc-free host reads as "default weights,
    /// no arts, no guards".
    ///
    /// REF: FUN_801F0450
    pub(super) fn refresh_battle_auto_combo_inputs(&mut self) {
        use legaia_actor_formats::battle_char_assembly as bca;
        const PLAYER_FILE_PROT: [u32; 3] = [863, 864, 865];
        const GUARD_TABLE_VA: u32 = 0x801F_672C;
        for (slot, &prot) in PLAYER_FILE_PROT.iter().enumerate() {
            if self.world.party.roster.members.get(slot).is_none() {
                continue;
            }
            let s = self.world.member_look_equipment(slot);
            let equipped = [s[0], s[1], s[2], s[3], s[4]];
            let Ok(bytes) = self.index.entry_bytes_extended(prot) else {
                continue;
            };
            let inputs = &mut self.world.battle.auto_combo.inputs[slot];
            if let Some(pack) = legaia_actor_formats::battle_data_pack::detect(&bytes)
                && let Ok(swings) = bca::swing_battle_animations(&bytes, &pack, &equipped)
            {
                let mut heads = [[0u8; 4]; 4];
                for sw in &swings {
                    if let Some(i) = sw.slot.checked_sub(bca::SWING_SLOT_BASE)
                        && let Some(h) = heads.get_mut(usize::from(i))
                    {
                        for (d, b) in h.iter_mut().zip(sw.anim.effect_script.iter()) {
                            *d = *b;
                        }
                    }
                }
                inputs.command_heads = Some(heads);
            }
            if let Ok(record0) = bca::decode_record0(&bytes)
                && let Some(bank_off) = record0
                    .get(0x58..0x5C)
                    .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]) as usize)
                && let Some(count) = record0.get(bank_off).copied()
            {
                let first = bank_off + 4;
                inputs.art_records = (0..usize::from(count))
                    .filter_map(|i| {
                        let at = first + i * bca::ART_RECORD_STRIDE;
                        record0
                            .get(at..at + bca::ART_RECORD_STRIDE)
                            .and_then(|r| <[u8; 0xD0]>::try_from(r).ok())
                    })
                    .collect();
                inputs.art_count = count;
            }
        }
        if let Some(rec) =
            legaia_overlay_images::static_overlay::overlay_map().by_label("battle_action")
            && let Ok(bytes) = self.index.entry_bytes(rec.prot_index)
            && let Ok(image) = legaia_overlay_images::static_overlay::as_loaded(&bytes, rec)
            && let Some(off) = GUARD_TABLE_VA.checked_sub(rec.base_va)
            && let Some(raw) = image.get(off as usize..off as usize + 8)
        {
            let mut guards = [0u16; 4];
            for (i, g) in guards.iter_mut().enumerate() {
                *g = u16::from_le_bytes([raw[i * 2], raw[i * 2 + 1]]);
            }
            self.world.battle.auto_combo.guards = Some(guards);
        }
    }
}

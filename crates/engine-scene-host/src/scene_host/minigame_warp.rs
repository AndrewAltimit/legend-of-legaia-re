//! Host half of the **mode-24 minigame door-warp**: drain
//! [`legaia_engine_minigame_scenes::minigame_state::MinigameState::pending_warp`], load the selected minigame's overlay off
//! the disc, and enter it.
//!
//! This is the missing link between the field VM and the five minigame rules
//! engines. The VM arm ([`legaia_engine_vm::field::host::FieldHost::minigame_door_warp`],
//! retail `FUN_801DE840` case `0x3e`) only publishes a `sub_id`; retail's
//! mode-24 init `FUN_80025980` is what turns that into a loaded overlay
//! (`FUN_8003EBE4(sub_id + 0x4D)`) and calls its init entry. This module is
//! that init: it resolves the same PROT entry through
//! [`legaia_engine_mode::minigame_entry::MinigameSubId::prot_index`], parses the overlay's
//! own tables, and installs the session.
//!
//! ## Why the overlay is the data source
//!
//! Each minigame's tuning data lives *in* the overlay the warp loads - the
//! fishing species table in `0972`, the slot payout table in `0975`, the Baka
//! roster in `0976`, the dome course ladder in `0977`, the dance chart in
//! `0980`. That is the same load the native host's debug hotkeys perform, so
//! wiring the warp does not introduce a second data path; it introduces the
//! *first player-reachable* caller of the existing one.
//!
//! ## The two dev slots
//!
//! `sub_id` 1 and 2 (`OTHER2` / `OTHER3`) are dev modules with no shipped
//! gameplay. A warp naming one is still a genuine retail site, so the host
//! completes the round trip immediately (arm + return warp) rather than
//! parking the script on a mode it can never leave.
// REF: FUN_80025980 (mode-24 OTHER INIT - the overlay load this mirrors)

use super::*;
use legaia_engine_mode::minigame_entry::MinigameSubId;

/// What draining a pending door-warp did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MinigameWarpOutcome {
    /// The minigame was entered; the world is now in its scene mode.
    Entered(MinigameSubId),
    /// The slot is a dev module the engine does not implement - the round trip
    /// completed immediately and the world is back in the field.
    DevSlotSkipped(MinigameSubId),
    /// The overlay read or table parse failed (no disc attached, or the entry
    /// did not decode). The round trip completed so the script can continue.
    LoadFailed(MinigameSubId),
    /// `sub_id` was outside the 7-id warp space - a desynced walk, not a
    /// minigame. Nothing happened.
    UnknownSubId(u8),
}

impl SceneHost {
    /// Read the overlay for `slot` in its statically-recovered loaded form.
    fn minigame_overlay_bytes(&self, slot: MinigameSubId) -> Option<Vec<u8>> {
        use legaia_overlay_images::static_overlay;
        let rec = static_overlay::overlay_map().by_prot_index(slot.prot_index())?;
        let raw = self.index.entry_bytes_extended(rec.prot_index).ok()?;
        static_overlay::as_loaded(&raw, rec).ok()
    }

    /// Drain a pending mode-24 door-warp, if one is armed.
    ///
    /// The winnings-accumulator zero and the departure-scene backup already ran
    /// in the VM host's arm ([`World::arm_minigame_warp`]), so this only has to
    /// load and install. Every failure arm completes the round trip through
    /// [`World::minigame_return_warp`] - a script that armed a warp must never
    /// be left in a mode with no exit.
    pub fn drain_minigame_warp(&mut self) -> Option<MinigameWarpOutcome> {
        let sub_id = self.world.minigames.pending_warp.take()?;
        let Some(slot) = MinigameSubId::from_sub_id(sub_id) else {
            self.world.minigames.host_launch_flags.clear();
            return Some(MinigameWarpOutcome::UnknownSubId(sub_id));
        };
        if !slot.is_playable() {
            self.world.minigame_return_warp();
            return Some(MinigameWarpOutcome::DevSlotSkipped(slot));
        }
        let Some(loaded) = self.minigame_overlay_bytes(slot) else {
            self.world.minigame_return_warp();
            return Some(MinigameWarpOutcome::LoadFailed(slot));
        };
        let entered = match slot {
            MinigameSubId::Fishing => self.enter_fishing_from_overlay(&loaded),
            MinigameSubId::SlotMachine => self.enter_slot_from_overlay(&loaded),
            MinigameSubId::BakaFighter => self.enter_baka_from_overlay(&loaded),
            MinigameSubId::MuscleDome => self.enter_muscle_from_overlay(&loaded),
            MinigameSubId::Dance => self.enter_dance_from_overlay(&loaded),
            MinigameSubId::Other2 | MinigameSubId::Other3 => false,
        };
        if entered {
            // Hand the score to the slot's own track, when it has one. Three
            // of the five overlay inits load a `music_01` entry of their own
            // and two inherit the scene's music ([`MinigameSubId::bgm_id`]);
            // queuing it as an op-`0x35` start is what makes both hosts reach
            // the same BGM director from one call. The native window's debug
            // launchers call `BootSession::start_global_bgm` directly, which
            // is the same track through the same director - this is the
            // *player-reachable* caller that was missing on both hosts.
            //
            // The arena is the exception: its init only loads the battle
            // theme and silences the scene's music; the play waits for the
            // fight start (`FUN_801D1510`'s `jal 0x80026478` at
            // `0x801D1548`), which the world's dome tick answers.
            match (slot, slot.bgm_id()) {
                (MinigameSubId::MuscleDome, Some(bgm)) => {
                    self.world.silence_for_minigame_bgm();
                    self.world.minigames.muscle_leg_bgm = Some(bgm);
                }
                (_, Some(bgm)) => self.world.swap_to_minigame_bgm(bgm),
                // The fishing init releases the field source before it
                // stages its own two tracks (`FUN_800266E0(0x8007052C)` at
                // `0x801CF26C..0x801CF274`); the shore starts the venue's.
                (MinigameSubId::Fishing, None) => self.world.silence_for_minigame_bgm(),
                // The dance init stops the field source and holds it open
                // (`FUN_801CEF54`); the song starts when the count-in clears.
                (MinigameSubId::Dance, None) => self.world.pause_for_minigame_bgm(),
                (_, None) => {}
            }
            log::info!("minigame warp: entered {}", slot.label());
            Some(MinigameWarpOutcome::Entered(slot))
        } else {
            self.world.minigame_return_warp();
            Some(MinigameWarpOutcome::LoadFailed(slot))
        }
    }

    /// Open a fishing session straight off the disc, outside a door warp:
    /// PROT 0972 read in its loaded form, then
    /// [`Self::enter_fishing_from_overlay`]. The play hosts' fishing
    /// launchers (the native window's `L`, the play page's picker row
    /// through `play_fishing_start`) both call this, so the overlay read is
    /// spelt once beside the warp's own. `false` when the overlay does not
    /// read or its tables do not decode.
    pub fn enter_fishing_from_disc(&mut self) -> bool {
        let Some(loaded) = self.minigame_overlay_bytes(MinigameSubId::Fishing) else {
            log::warn!("fishing: PROT 0972 did not read in its loaded form");
            return false;
        };
        if !self.enter_fishing_from_overlay(&loaded) {
            log::warn!("fishing: species / spawn / cadence tables did not decode");
            return false;
        }
        true
    }

    /// PROT 0972's species / spawn / cadence tables -> a live
    /// [`legaia_engine_fishing::fishing::PondSession`] through
    /// [`legaia_engine_core::world::World::enter_fishing_session`], which runs the
    /// bring-up's rod and lure ownership scans and seeds the session from the
    /// persistent save-block words (`exit_fishing` banks them back).
    ///
    /// The venue variant (`DAT_801d90d0`) comes off the departure scene the
    /// way the driver's setup state picks it
    /// ([`legaia_engine_fishing::fishing::venue_for_departure_scene`]): the Sebucus door
    /// (`map02`) opens Vidna, the Karisto door (`map03`) opens Buma. The
    /// suspended scene is still loaded here, so its raw CDNAME `#define` is
    /// the id retail backs up. A launcher that opens a session from any other
    /// scene gets Buma, the variant's zero.
    pub fn enter_fishing_from_overlay(&mut self, loaded: &[u8]) -> bool {
        let Some(tables) = legaia_engine_fishing::fishing::FishingTables::from_overlay(loaded)
        else {
            return false;
        };
        use legaia_engine_fishing::fishing::{VENUE_SCENE_BUMA, VENUE_SCENE_VIDNA};
        let departure = self
            .scene
            .as_ref()
            .map(|sc| sc.start + legaia_prot::cdname::RAW_TOC_INDEX_OFFSET);
        let venue = departure.map_or(0, |id| {
            legaia_engine_fishing::fishing::venue_for_departure_scene(id, 0)
        });
        let venue_map = self.fishing_venue_map(venue);
        self.world.enter_fishing_session(&tables, venue, venue_map);
        // Both signboards stand on the overworld; a launcher opens the pond
        // from a field scene.
        let overworld = matches!(departure, Some(VENUE_SCENE_BUMA | VENUE_SCENE_VIDNA));
        self.world.minigames.fishing_venue.cell_cue_far = if overworld {
            legaia_engine_minigame_scenes::fishing_venue::OVERWORLD_CUE_FAR
        } else {
            legaia_engine_minigame_scenes::dance_venue::VENUE_CUE_FAR
        };
        self.world.minigames.fishing_sfx_bundle = self.fishing_venue_sfx_bundle();
        // The point-exchange venue pages ride the same overlay image. Decoded
        // here, on the entry the door warp shares, rather than by each host's
        // own launcher: the door path used to install none, so the exchange
        // was unusable after walking into the venue on either host. Row names
        // come off the SCUS item table the boot already installed.
        let names = self
            .world
            .menu
            .text
            .as_ref()
            .and_then(|t| t.item_names.as_ref());
        let venues = legaia_minigame_formats::fishing_exchange::parse(loaded).map(|ex| {
            [0usize, 1].map(|v| {
                legaia_engine_fishing::fishing::PrizeExchange::from_asset(v, &ex.venues[v], names)
            })
        });
        self.world.minigames.fishing_prize_venues = venues;
        // The hub menu's rows and help pages ride the same image.
        self.world.minigames.fishing_hub_text =
            legaia_engine_fishing::fishing_hub::FishingHubText::from_overlay(loaded);
        // And the HUD sprite table every glyph, digit and gauge cap is cut
        // from (`FUN_801D63B0`'s records).
        self.world.minigames.fishing_sprites =
            legaia_minigame_formats::fishing_sprites::parse(loaded);
        // And the landed fish's showcase poses (`DAT_801D8534` / `DAT_801D7E30`).
        self.world.minigames.fishing_catch_poses =
            legaia_minigame_formats::fishing_species::parse_catch_poses(loaded).unwrap_or_default();
        // And the lure row's captions, the labels resolved through the
        // same item table the exchange rows use.
        let names = self
            .world
            .menu
            .text
            .as_ref()
            .and_then(|t| t.item_names.as_ref());
        self.world.minigames.fishing_captions =
            legaia_minigame_formats::fishing_captions::parse(loaded).map(|raw| {
                legaia_engine_minigame_scenes::minigame_state::FishingCaptionText::resolve(
                    &raw,
                    |id| names.and_then(|n| n.name(id)).map(str::to_string),
                )
                .with_species_names(loaded)
            });
        // And the lead's two ambient-ripple part records.
        self.world.minigames.fishing_venue.ripple_records =
            legaia_engine_minigame_scenes::fishing_venue::RippleRecords::from_overlay(
                loaded,
                legaia_minigame_formats::fishing_species::FISHING_OVERLAY_BASE_VA,
            );
        true
    }

    /// The venue the cast lure lands in: the fishing venue scene's (`other1`,
    /// the bundle whose overlay slot is PROT 0972) `.MAP` extended footprint,
    /// which is the `_DAT_1F8003EC` floor buffer, plus its `+0x10000` region block,
    /// anchored on the lead angler's seat for `venue`
    /// ([`legaia_engine_minigame_scenes::fishing_venue::lead_spawn`]) and cast along his rest facing
    /// `0x800` - retail's lure spawn reads the lead actor's `+0x14` / `+0x18`
    /// and `+0x26` (`0x801CFC78..0x801CFC98`). `None` when the bundle does not
    /// resolve; the session then
    /// runs with no water class, as the far-band ladder does.
    ///
    /// One builder for the warp and both play hosts' launchers, and the same
    /// scene the minigames page reads its lure venue from, so the lure's
    /// walk-grid drift and water class come off the same bytes on every host
    /// whichever scene the session was opened from.
    pub fn fishing_venue_map(
        &self,
        venue: usize,
    ) -> Option<legaia_engine_fishing::fishing::PondVenue> {
        let scene = legaia_engine_scene::scene::Scene::load(
            &self.index,
            legaia_engine_minigame_scenes::fishing_scene::FISHING_VENUE_SCENE,
        )
        .ok()?;
        let idx = scene.field_map_index(&self.index)?;
        let map = self.index.entry_bytes_extended(idx).ok()?;
        let region_block = scene.field_map_region_block(&self.index).ok().flatten();
        let lead = legaia_engine_minigame_scenes::fishing_venue::party_placements(venue)[0];
        let (anchor_x, anchor_y, anchor_z) =
            legaia_engine_minigame_scenes::fishing_venue::lead_anchor(venue, Some(&map));
        Some(legaia_engine_fishing::fishing::PondVenue {
            map,
            region_block,
            anchor_x,
            anchor_z,
            anchor_y,
            facing: lead.facing,
            rod_mesh: legaia_engine_minigame_scenes::fishing_rod::rod_mesh_from_scene(&scene),
        })
    }

    /// The `other1` venue's event-scripts container, the fishing init's
    /// runtime SFX bank ([`legaia_engine_minigame_scenes::minigame_state::MinigameState::fishing_sfx_bundle`]).
    /// Empty when the venue scene does not load.
    fn fishing_venue_sfx_bundle(&self) -> Vec<u8> {
        legaia_engine_scene::scene::Scene::load(
            &self.index,
            legaia_engine_minigame_scenes::fishing_scene::FISHING_VENUE_SCENE,
        )
        .ok()
        .and_then(|scene| scene.find_event_scripts().map(|s| s.bytes.to_vec()))
        .unwrap_or_default()
    }

    /// PROT 0975's payout table -> a live [`legaia_engine_minigames::slot_machine::SlotMachine`].
    ///
    /// The playing balance is assigned from the casino coin bank, which is the
    /// overlay init's own `DAT_801d4114 = _DAT_800845A4`; `exit_slot_machine`
    /// performs the symmetric state-100 commit back.
    fn enter_slot_from_overlay(&mut self, loaded: &[u8]) -> bool {
        // The literal LCG seed the slot overlay's init writes to
        // `DAT_801d3c80`.
        use legaia_engine_minigames::slot_machine::SLOT_RNG_SEED;
        let Some(payouts) = legaia_minigame_formats::slot_payout::parse(loaded) else {
            return false;
        };
        let balance = self.world.minigames.casino_coins as i32;
        let paylines = legaia_minigame_formats::minigame_slot_scene::parse_paylines(loaded)
            .unwrap_or_default();
        // The init's `efect.dat` load (raw TOC `0x4B1`): the runtime SFX
        // descriptor bank every cue the machine raises resolves through.
        self.world.minigames.slot_sfx_bundle = self
            .index
            .entry_bytes_extended(
                legaia_minigame_formats::minigame_sfx::SLOT_SFX_BANK_PROT_INDEX as u32,
            )
            .map(|b| b.to_vec())
            .unwrap_or_default();
        self.world.enter_slot_machine(
            legaia_engine_minigames::slot_machine::SlotMachine::new(
                payouts,
                SLOT_RNG_SEED,
                balance,
            )
            .with_paylines(paylines),
        );
        true
    }

    /// PROT 0976's roster + action tables -> a live
    /// [`legaia_engine_minigames::baka_fighter::BakaFight`].
    ///
    /// The cabinet boots at its attract card ([`BakaFight::with_attract`]),
    /// exactly as retail's sub-id-4 init leaves it at state `0x00`: the
    /// player select seats the picked party fighter, the opponent is the
    /// cabinet's first rung ([`legaia_engine_minigames::baka_fighter::first_rung_roster`]), and
    /// the cabinet climbs the ladder from there. Roster `0` only holds the
    /// player seat until the pick replaces it.
    ///
    /// [`BakaFight::with_attract`]: legaia_engine_minigames::baka_fighter::BakaFight::with_attract The RNG seed is frame-derived,
    /// so a replayed pad stream stays deterministic.
    fn enter_baka_from_overlay(&mut self, loaded: &[u8]) -> bool {
        let Some(opponents) = legaia_minigame_formats::baka_opponents::parse(loaded) else {
            return false;
        };
        let Some(actions) = legaia_minigame_formats::baka_opponents::parse_actions(loaded) else {
            return false;
        };
        let frame = self.world.frame as u32;
        let opponent = legaia_engine_minigames::baka_fighter::first_rung_roster();
        let seed = legaia_engine_minigames::baka_fighter::BAKA_RNG_BASE ^ frame;
        let Some(fight) = legaia_engine_minigames::baka_fighter::BakaFight::from_tables(
            &opponents, &actions, 0, opponent, seed,
        ) else {
            return false;
        };
        let index = &self.index;
        let fight =
            match legaia_engine_minigames::baka_fighter::BakaScoreTables::from_overlay(loaded) {
                Some(tables) => fight.with_score_tables(tables),
                None => fight,
            };
        let fight = fight
            .with_roster_clip_headers(legaia_engine_minigames::baka_fighter::roster_clip_headers(
                |i| index.entry_bytes(i as u32).ok().map(|b| b.to_vec()),
            ))
            .with_special_cameras(legaia_engine_minigames::baka_duel::parse_special_cameras(
                loaded,
            ))
            .with_impact_overlay(loaded)
            .with_overlay_text(loaded)
            .with_attract();
        self.world.enter_baka_fighter(fight);
        true
    }

    /// The battle overlay's hand command-id table -> a live
    /// [`legaia_engine_battle_menus::muscle_dome_session::MuscleDomeSession`].
    ///
    /// `loaded` here is PROT **0977** (the arena door/init slot the warp
    /// selects), but the contest's own tables live in the battle overlay
    /// (PROT 0898) - the arena reuses the battle engine wholesale. Both are
    /// read; the damage model is installed when 0898 decodes, and the leg
    /// resolves without one when it does not (the same disclosed fallback the
    /// native launcher takes).
    fn enter_muscle_from_overlay(&mut self, _loaded: &[u8]) -> bool {
        use legaia_engine_battle_menus::muscle_dome_session::{MuscleCard, MuscleDomeSession};
        use legaia_engine_minigames::muscle_dome::{DomeCombatant, DomeDamageModel};
        use legaia_minigame_formats::muscle_dome as md;
        use legaia_overlay_images::static_overlay;

        /// The victory caption's Seru index. It names a *string*, not a prize.
        const CAPTION_SERU_INDEX: u8 = 1;

        // The init's by-index load into the buffer `_DAT_8007B8D0` points at:
        // the arena's runtime SFX descriptor bundle (the hub's tally cues).
        self.world.minigames.muscle_sfx_bundle = self
            .index
            .entry_bytes_extended(
                legaia_minigame_formats::minigame_sfx::ARENA_SFX_BUNDLE_PROT_INDEX as u32,
            )
            .map(|b| b.to_vec())
            .unwrap_or_default();

        let Some(rec) =
            static_overlay::overlay_map().by_prot_index(md::MUSCLE_OVERLAY_PROT_INDEX as u32)
        else {
            return false;
        };
        let Ok(raw) = self.index.entry_bytes_extended(rec.prot_index) else {
            return false;
        };
        let Ok(battle) = static_overlay::as_loaded(&raw, rec) else {
            return false;
        };
        let Some(commands) = md::hand_command_ids(&battle) else {
            return false;
        };
        // The lead fighter - swing costs, HP, AP pool, stat profile - through
        // the one builder the native window's launcher uses too.
        let lead = self.dome_lead_fighter(&commands);
        // The record the legs seat: retail's Vahn unless the host picked
        // another (`World::set_muscle_fighter`).
        let fighter_slot = self.world.minigames.fighter_index() as u32;
        let hand: [MuscleCard; legaia_engine_minigames::muscle_dome::HAND_SLOTS] =
            std::array::from_fn(|i| MuscleCard {
                command_id: commands[i],
                cost: lead.costs[i],
            });
        let opp_hand: [MuscleCard; legaia_engine_minigames::muscle_dome::HAND_SLOTS] =
            std::array::from_fn(|i| MuscleCard {
                command_id: commands[i],
                cost: DOME_FAVORED_COST,
            });
        // The opponent is the contest's own ladder rung: the arena stages
        // `(course, round)` off its unlock flags (`DomeContest::from_overlay`,
        // the entry `FUN_801CEA6C` runs on a zero sub-id word), and the rung
        // names an ordinary PROT 867 monster. Only a disc whose ladder or
        // archive does not decode keeps the stand-in.
        let arena_raw = self
            .index
            .entry_bytes_extended(
                legaia_engine_minigames::muscle_dome::ARENA_OVERLAY_PROT_INDEX as u32,
            )
            .ok();
        if self.world.minigames.muscle_contest.is_none() {
            let flags = self.world.muscle_contest_flags();
            self.world.minigames.muscle_contest = arena_raw.as_deref().and_then(|a| {
                legaia_engine_minigames::muscle_dome::DomeContest::from_overlay(a, &flags)
            });
        }
        let (course, round) = self
            .world
            .minigames
            .muscle_contest
            .as_ref()
            .map_or((0, 0), |c| (c.course(), c.round()));
        let opponent_record = arena_raw
            .as_deref()
            .and_then(legaia_engine_minigames::muscle_dome::parse_course_ladder)
            .and_then(|ladder| {
                let rounds = &ladder.get(course)?.rounds;
                let n = (round as usize).min(rounds.len().saturating_sub(1));
                Some(rounds.get(n)?.monster_id as u16)
            })
            .and_then(|id| {
                let archive = self.index.entry_bytes_extended(867).ok()?;
                legaia_actor_formats::monster_archive::record(&archive, id).ok()?
            })
            .filter(|r| r.hp > 0);
        let (opponent, opponent_hp, opponent_budget) = match opponent_record.as_ref() {
            Some(r) => {
                let bs = r.battle_stats();
                (
                    DomeCombatant {
                        hp_max: r.hp,
                        int: bs[4],
                        udf: bs[2],
                        ldf: bs[3],
                        element: r.element,
                    },
                    i32::from(r.hp),
                    Some(bs[0])
                        .filter(|&a| a > 0)
                        .unwrap_or(DOME_STANDIN_BUDGET),
                )
            }
            None => (DOME_STANDIN_COMBATANT, DOME_STANDIN_HP, DOME_STANDIN_BUDGET),
        };
        let opponent_name = opponent_record.as_ref().map(|r| r.name.clone());
        let hp = [lead.hp, opponent_hp];
        let mut session = MuscleDomeSession::new(
            hand,
            opp_hand,
            [lead.budget, opponent_budget],
            hp,
            CAPTION_SERU_INDEX,
        );
        // The plate's maximum is the record's, not the entry HP: a leg
        // entered hurt shows `hp / max`, never `hp / hp`.
        session.set_hp_max(0, lead.hp_max);
        if let Some(name) = opponent_name.filter(|n| !n.is_empty()) {
            session.set_opponent_name(name);
        }
        let seed = legaia_engine_mode::minigame_entry::DOME_SEED_SALT ^ self.world.frame as u32;
        if let Some(model) =
            DomeDamageModel::from_battle_overlay(&raw, [lead.profile, opponent], hp, seed)
        {
            session.install_damage_model(model);
        }
        // The fighter's normal-art catalog, so the turn resolves the retail
        // action queue rather than four bare swings: the dome's Attack runs
        // the same tokenizer the battle's Arts command does, and a matched
        // art then indexes its own move-power row.
        let catalog = self.dome_art_catalog();
        if !catalog.is_empty() {
            session.install_art_catalog(0, catalog);
        }
        // ... and the whole bank, which the turn's queue walks with the
        // Hyper arm open to a fighter carrying a Ra-Seru.
        let bank = legaia_engine_battle_menus::muscle_dome_session::art_bank_for(
            &self.world.tables.art_records,
            self.world.caster_character(0),
        );
        session.install_art_bank(0, bank);
        // The Auto attack: the record's two saved command strings (the
        // entry opens over them, the review writes them back) and the disc
        // inputs the round's `FUN_801F0450` rebuild reads - the same
        // per-character inputs the field scene staged for the regular
        // battle's Auto.
        if let Some(rec) = self.world.party.roster.members.get(fighter_slot as usize) {
            use legaia_save::AutoCommandBand;
            session.set_auto_command_strings(
                rec.auto_command_string(AutoCommandBand::Primary),
                rec.auto_command_string(AutoCommandBand::Secondary),
                // The dome's gauge pair is one value (`+0x154 == +0x156`),
                // so `sltu` reads false: the secondary band.
                AutoCommandBand::for_gauge(lead.budget, lead.budget),
            );
            let staged = &self.world.battle.auto_combo.inputs[fighter_slot as usize];
            let skills = rec.displayed_skills();
            let n = (skills.count as usize).min(skills.ids.len());
            // The entry's Triangle list pages over the same record's learned
            // arts, as the arena's copy of the battle pager reads it.
            session.set_arts_list_owner(fighter_slot as u8, n as u8);
            let bits = rec.ability_bits();
            session.install_auto_inputs(
                legaia_engine_battle_menus::muscle_dome_session::DomeAutoInputs {
                    command_heads: staged.command_heads,
                    guards: self.world.battle.auto_combo.guards,
                    art_records: staged.art_records.clone(),
                    art_count: staged.art_count,
                    learned: skills.ids[..n].to_vec(),
                    char_id: fighter_slot as u8 + 1,
                    ability_high: u32::from_le_bytes([bits[4], bits[5], bits[6], bits[7]]),
                    opponent_swing_class: opponent_record.as_ref().map_or(0, |r| r.swing_class),
                },
            );
        }
        // The special-battle word retail's arena entry (`FUN_801CEA6C`)
        // seeds: `0x101` / `0x111` / `0x321` from story flags `0x536` /
        // `0x537` / `0x538`, `1` with none of them set. It forbids the Item
        // chip on every unlocked course and the Ra-Seru chip on Master, and
        // it is per battle rather than per fighter - so the session gets it
        // whether or not a magic loadout follows.
        let special = self.world.dome_special_word();
        session.set_special_word(special);
        // The Ra-Seru (magic) command class.
        if let Some(magic) =
            legaia_engine_world_views::muscle_dome::magic_loadout_for(&self.world, 0, special)
        {
            session.install_magic(0, magic);
        }
        // The opponent picks through the battle's monster AI
        // (`FUN_801DABA4` -> `FUN_801E9FD4`) over its own record: its magic
        // ids against the world's spell catalog, its AGL budget over its own
        // candidate swings.
        if let Some(r) = opponent_record.as_ref() {
            let def = legaia_engine_battle::monster_catalog::monster_def_from_record(r);
            let spells = def
                .magic_attacks
                .iter()
                .filter_map(|id| self.world.tables.spell_catalog.get(*id).cloned())
                .collect();
            session.install_opponent_ai(
                legaia_engine_battle_menus::muscle_dome_session::DomeOpponentAi::new(def, spells),
            );
        }
        // The bodies the play-out moves: the lead's battle form and the
        // seated monster, with the clips, reach and size class the battle's
        // approach and reactions read.
        let monster_id = opponent_record.as_ref().map(|r| r.id);
        if let Some(bodies) = self.dome_choreo_bodies(fighter_slot, monster_id) {
            session.install_choreo(bodies);
        }
        self.world.enter_muscle_dome(session);
        // The leg itself is an ordinary battle against the rung's monster
        // (`FUN_801D1510`: formation cell `DAT_8007BD0C`, mode `0x14`), staged
        // here and opened by the dome tick when the hub hands over. The
        // battle loader seats the monster off the catalog, which holds only
        // the departure scene's own formations, so the rung's record joins it.
        self.world.minigames.muscle_battle_monster = None;
        if let (Some(id), Some(archive)) = (monster_id, self.monster_archive_bytes()) {
            let cat = legaia_engine_battle::monster_catalog::catalog_from_monster_archive(
                &archive,
                &[id],
            );
            if let Some(def) = cat.by_id.into_values().next() {
                self.world.tables.monster_catalog.insert(def);
                self.world.minigames.muscle_battle_monster = Some(id);
            }
        }
        true
    }

    /// The dome play-out's two bodies: the fighter `char_slot`'s battle form
    /// (player battle file `863 + slot`) and monster `monster_id` (PROT 867).
    /// `None` when either does not decode.
    fn dome_choreo_bodies(
        &self,
        char_slot: u32,
        monster_id: Option<u16>,
    ) -> Option<[legaia_engine_battle_menus::muscle_dome_session::choreo::ChoreoBody; 2]> {
        use legaia_engine_battle_menus::muscle_dome_session::choreo::ChoreoBody;
        let player = self
            .index
            .entry_bytes_extended(
                legaia_actor_formats::battle_texture_catalog::PLAYER_FILE_ENTRIES[0]
                    + char_slot.min(2),
            )
            .ok()?;
        let archive = self.index.entry_bytes_extended(867).ok()?;
        Some([
            ChoreoBody::fighter(&player, char_slot)?,
            ChoreoBody::monster(&archive, monster_id?)?,
        ])
    }

    /// The dome fighter's normal-art rows in grid order, through the shared
    /// filter. Empty when the world carries no art records, which resolves as
    /// plain swings - retail's own answer for a character with no arts.
    fn dome_art_catalog(&self) -> Vec<(legaia_art::ActionConstant, Vec<legaia_art::Command>)> {
        let character = self.world.caster_character(0);
        legaia_engine_battle_menus::muscle_dome_session::art_catalog_for(
            &self.world.tables.art_records,
            character,
        )
    }

    /// PROT 0980's baked step chart -> a live [`legaia_engine_minigames::dance::DanceGame`].
    ///
    /// The door warp opens the floor the hall's script asked for: the overlay's
    /// state 1 reads it off story flags `0x133` / `0x134` / `0x135` / `0x428`
    /// ([`legaia_engine_minigames::dance::dance_mode_from_flags`]), so the qualifier, the finals,
    /// the how-to demo and free play each seat their own cast and song
    /// length.
    fn enter_dance_from_overlay(&mut self, loaded: &[u8]) -> bool {
        let mode = legaia_engine_minigames::dance::dance_mode_from_flags(|f| {
            self.world.system_flag_test(f)
        });
        self.enter_dance_in_mode(loaded, mode)
    }

    /// Start the dance in `mode` straight off the hall's overlay, without a
    /// door warp or a story-flag read: the how-to tutorial (retail's setumei
    /// floor, with the Disco King actor `World::enter_dance` installs) that
    /// the native window's `U` key and the play page's minigame picker
    /// open. `false` when the overlay does not read or its chart does not
    /// parse; the world is then untouched.
    pub fn start_dance_mode(&mut self, mode: legaia_engine_minigames::dance::DanceMode) -> bool {
        let Some(loaded) = self.minigame_overlay_bytes(MinigameSubId::Dance) else {
            return false;
        };
        self.world.hold_minigame_story_flags();
        let entered = self.enter_dance_in_mode(&loaded, mode);
        if !entered {
            self.world.minigames.host_launch_flags.clear();
        }
        entered
    }

    /// The shared tail of every dance entry: the chart for `mode`, the
    /// hall's clip bank, the SFX bundle, then `World::enter_dance`.
    fn enter_dance_in_mode(
        &mut self,
        loaded: &[u8],
        mode: legaia_engine_minigames::dance::DanceMode,
    ) -> bool {
        let Some(mut game) =
            legaia_engine_minigames::dance::DanceGame::from_overlay_for_mode(loaded, mode)
        else {
            return false;
        };
        // The hall's choreography bank times each judge move (retail rebinds
        // the standing loop off the clip's own end flag).
        if let Some(bank) = legaia_engine_minigame_scenes::dance_venue::dance_clip_bank(&self.index)
        {
            game.attach_clip_bank(&bank);
        }
        self.stage_dance_sfx_bundle();
        self.world.minigames.dance_tutorial_text =
            legaia_engine_minigames::dance_tutorial::TutorialText::from_overlay(loaded);
        self.world.enter_dance(game);
        true
    }

    /// The dance overlay init's `efect.dat` load (extraction PROT 1228) into
    /// the current-bundle slot `_DAT_8007B8D0` (`0x801CF164..0x801CF16C`,
    /// PROT 0980): the runtime SFX descriptor rows every `>= 0x200` cue the
    /// dance writes to the ring resolves through. Every dance entry calls
    /// this - the door warp here, and the native window's launcher.
    pub fn stage_dance_sfx_bundle(&mut self) {
        self.world.minigames.dance_sfx_bundle = self
            .index
            .entry_bytes_extended(
                legaia_minigame_formats::dance_art::DANCE_SFX_BANK_PROT_INDEX as u32,
            )
            .map(|b| b.to_vec())
            .unwrap_or_default();
    }
}

/// Flat favored-class swing cost: the opponent's every card, and a lead card
/// whose swing record does not resolve.
pub const DOME_FAVORED_COST: u16 = 0x1E;
/// Stand-in turn budget, for a fighter with no AGL.
pub const DOME_STANDIN_BUDGET: u16 = 120;
/// Stand-in HP, for a fighter with no HP.
pub const DOME_STANDIN_HP: i32 = 400;
/// Stand-in stat profile, for a fighter with no record.
pub const DOME_STANDIN_COMBATANT: legaia_engine_minigames::muscle_dome::DomeCombatant =
    legaia_engine_minigames::muscle_dome::DomeCombatant {
        hp_max: DOME_STANDIN_HP as u16,
        int: 60,
        udf: 40,
        ldf: 40,
        element: 0,
    };

/// The Muscle Dome's lead fighter as a contest stages it: the card costs,
/// entry HP, AP pool and damage-roll profile. See
/// [`SceneHost::dome_lead_fighter`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DomeLeadFighter {
    /// Per-card AP cost, in hand order.
    pub costs: [u16; legaia_engine_minigames::muscle_dome::HAND_SLOTS],
    /// Entry HP (the lead record's live `+0x106`).
    pub hp: i32,
    /// Maximum HP (the lead record's `+0x104`), which the entry HP does not
    /// reach after a leg that cost HP the interval did not hand back.
    pub hp_max: i32,
    /// AP pool (the lead record's live AGL `+0x110`).
    pub budget: u16,
    /// Damage-roll profile (max HP `+0x104`, live INT / UDF / LDF).
    pub profile: legaia_engine_minigames::muscle_dome::DomeCombatant,
}

impl SceneHost {
    /// The lead fighter a Muscle Dome contest stages, for the hand's
    /// `commands`: per-card cost from the lead's equipped-section swing
    /// records (`+0x74`, the bytes the Arts gauge reads; the player battle
    /// file PROT 0863), entry HP from the lead record's live `+0x106` over its
    /// `+0x104` maximum, the AP pool from live AGL (`+0x110`) and the damage
    /// profile from live INT / UDF / LDF - the `+0x14e` / `+0x154` battle-actor
    /// fields retail copies them into.
    ///
    /// The one builder for every entry. The arena-door warp used flat
    /// favored costs, a 120 AP pool and a 60/40/40 stand-in profile while the
    /// native window's debug launcher read all four off the lead record, so
    /// a player who walked into the dome fought a different fighter from
    /// the one the hotkey staged - on both hosts, because the door is the
    /// shared path. A field that does not resolve keeps its stand-in.
    pub fn dome_lead_fighter(
        &self,
        commands: &[u8; legaia_engine_minigames::muscle_dome::HAND_SLOTS],
    ) -> DomeLeadFighter {
        let lead = self
            .world
            .party
            .roster
            .members
            .get(self.world.minigames.fighter_index());
        let swing = self.lead_swing_costs();
        let costs = std::array::from_fn(|i| {
            swing
                .and_then(|c| c.get(usize::from(commands[i].wrapping_sub(0x0C))).copied())
                .filter(|&c| c > 0)
                .map_or(DOME_FAVORED_COST, u16::from)
        });
        let hp_mp = lead.map(|r| r.hp_mp_sp());
        let hp_max = hp_mp
            .map(|h| h.hp_max)
            .filter(|&h| h > 0)
            .unwrap_or(DOME_STANDIN_COMBATANT.hp_max);
        let hp = hp_mp
            .map(|h| i32::from(h.hp_cur))
            .filter(|&h| h > 0)
            .unwrap_or(i32::from(hp_max));
        let live = lead.map(|r| r.live_stats());
        let budget = live
            .map(|l| l.agl)
            .filter(|&a| a > 0)
            .unwrap_or(DOME_STANDIN_BUDGET);
        let profile = match live {
            Some(l) => legaia_engine_minigames::muscle_dome::DomeCombatant {
                hp_max,
                int: l.int,
                udf: l.udf,
                ldf: l.ldf,
                element: 0,
            },
            None => DOME_STANDIN_COMBATANT,
        };
        DomeLeadFighter {
            costs,
            hp,
            hp_max: i32::from(hp_max),
            budget,
            profile,
        }
    }

    /// The lead's four direction-swing AP costs (commands `0x0C..=0x0F`), off
    /// the lead's equipped sections of the player battle file (PROT 0863).
    /// `None` when the file or its equipped sections do not decode.
    pub fn lead_swing_costs(&self) -> Option<[u8; 4]> {
        let fighter = self.world.minigames.fighter_index();
        let raw = self
            .index
            .entry_bytes_extended(
                legaia_actor_formats::battle_texture_catalog::PLAYER_FILE_ENTRIES[0]
                    + fighter.min(2) as u32,
            )
            .ok()?;
        let pack = legaia_actor_formats::battle_data_pack::parse(&raw).ok()?;
        let equipped: [u8; 5] = self
            .world
            .party
            .roster
            .members
            .get(fighter)
            .map(|rec| {
                let slots = rec.equipment().slots;
                [slots[0], slots[1], slots[2], slots[3], slots[4]]
            })
            .unwrap_or_default();
        let swings = legaia_actor_formats::battle_char_assembly::swing_battle_animations(
            &raw, &pack, &equipped,
        )
        .ok()?;
        let mut costs = [0u8; 4];
        for s in &swings {
            let i = s.slot.checked_sub(0xC)? as usize;
            if i < 4 {
                // A run's weapon specialty prices the card as it prices the
                // battle arm (`refresh_battle_swing_costs`).
                costs[i] = self
                    .world
                    .run_arm_cost(fighter, s.item_id as u8)
                    .filter(|_| i < 3)
                    .unwrap_or(s.cost);
            }
        }
        Some(costs)
    }
}

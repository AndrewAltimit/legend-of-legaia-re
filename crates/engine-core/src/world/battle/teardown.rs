//! Battle teardown: finish / loot / field restore, and the monster-slot render
//! bridge.

use super::*;
use legaia_engine_mode::mode::SceneMode;

impl World {
    /// How long the post-battle spoils panel stays up, in sim ticks
    /// (~3 s at the 100 Hz sim clock).
    pub const SPOILS_BANNER_FRAMES: u16 = 300;

    /// A dialog line as display text: printable ASCII as itself, each
    /// `0xC1 k` name escape spliced with roster record `k`'s name (`0x63` =
    /// the party leader), every other `0xC0..=0xCF` escape dropped with its
    /// operand.
    pub fn expand_name_escapes(&self, raw: &[u8]) -> String {
        let mut out = String::new();
        let mut i = 0;
        while i < raw.len() {
            let b = raw[i];
            if (0xC0..=0xCF).contains(&b) {
                let op = raw.get(i + 1).copied().unwrap_or(0);
                if b == 0xC1 {
                    let slot = if op == 0x63 {
                        self.party_roster_slot(0)
                    } else {
                        usize::from(op)
                    };
                    let name = self
                        .party
                        .roster
                        .members
                        .get(slot)
                        .map(|m| m.name())
                        .filter(|n| !n.trim().is_empty())
                        .unwrap_or_else(|| format!("Member {}", slot + 1));
                    out.push_str(&name);
                }
                i += 2;
                continue;
            }
            if legaia_game_tables::menu_pool::is_glyph(b) {
                out.push(char::from(b));
            }
            i += 1;
        }
        out
    }

    /// The battle exit's party loop, run on every exit before the party's
    /// HP is persisted: the status words clear unless the special-battle word
    /// carries the arena bit, and a member at 0 HP stands up at 1
    /// ([`vm::battle_formulas::battle_exit_party_reset`]). The cleared word is
    /// what reaches the character record, so the party's statuses do not
    /// outlive an ordinary battle.
    ///
    /// The word is written to the record's `+0x12E` as each party tick of
    /// that frame copies it (`FUN_80047430`, `0x80048040`): the field HUD
    /// reads it there. An arena leg keeps the whole word, the bits a cast or
    /// the Rage passive wrote straight into it included, and the tracker is
    /// stood on the records again for the next leg.
    fn battle_exit_party_reset(&mut self) {
        let word = self.special_battle_word();
        let n = usize::from(self.party.party_count).min(self.actors.len());
        let mut from_records = self.party.roster.members.len() > n;
        for member in 0..n {
            // The tracker holds the word; any non-zero stand-in asks the
            // kernel whether it survives.
            let hp0 = self.actors[member].battle.hp;
            let (status, hp) =
                legaia_engine_battle_vm::battle_formulas::battle_exit_party_reset(word, 1, hp0);
            if status == 0 {
                self.battle.status_effects.drop_slot(member as u8);
                self.actors[member].battle.field_flags = 0;
            }
            let slot = self.party_roster_slot(member);
            let kept = self.raw_status_word(member as u8);
            from_records |=
                slot != member || kept != self.battle.status_effects.display_flags(member as u8);
            self.store_record_word(slot, kept);
            let b = &mut self.actors[member].battle;
            if hp != b.hp {
                b.hp = hp;
                b.liveness = 1;
            }
        }
        // The members who sat the fight out have theirs on the record alone.
        if from_records {
            self.adopt_record_statuses();
        }
    }

    /// Resolve a finished battle and return to the field.
    ///
    /// On [`BattleEndCause::MonsterWipe`] applies loot (XP / gold / drops /
    /// level-ups) via [`Self::apply_battle_loot`] against the captured
    /// formation. On [`BattleEndCause::PartyWipe`] the retail gate in MAIN
    /// INIT's back-from-battle arm (`FUN_8003AEB0` `0x8003B598..0x8003B5F0`)
    /// forks on story-flag index 0, the scripted-loss latch (`0x80085758`
    /// bit `0x80` = system flag 0 in the port's MSB-first bank):
    ///
    /// - latch **set** (a scripted-loss battle, e.g. the Rim Elm ambush):
    ///   the wipe returns to the field like any battle end and MAIN INIT
    ///   consumes the latch (`andi 0x7f` at `0x8003B608`) - the story
    ///   continues, no game over.
    /// - latch **clear**: the hand-off stores `game_mode = 0x16` (CARD
    ///   INIT) + `_DAT_8007BB00 = 1` and pauses the BGM
    ///   (`jal 0x800266E0(0x8007052C)` at `0x8003B5EC` - the same primitive
    ///   as BGM sub-op 2). The port raises [`Self::game_over`], queues the
    ///   pause instead of the field-BGM restore, and **defers** the field
    ///   restore ([`Self::game_over_hold`]) so hosts hold the frozen battle
    ///   frame until [`Self::resolve_game_over_hold`].
    ///
    /// Both wipe arms clear story-flag index 1 (`andi 0xbf` at
    /// `0x8003B5A0`); every other ending **sets** it (`ori 0x40` at
    /// `0x8003B58C`) - the script-readable battle outcome
    /// ([`legaia_engine_battle::battle_return_flags`]). Non-wipe endings restore the field
    /// actor snapshot, drop the encounter session into its grace window, and
    /// flip the scene mode back to [`SceneMode::Field`].
    // REF: FUN_8003AEB0 (the back-from-battle game-over gate this folds)
    pub(in crate::world) fn finish_battle(&mut self) {
        if self.game_over_hold {
            // The wipe hold parks the scene in Battle mode, so a host that
            // keeps ticking the world re-runs the action SM's wipe scan and
            // re-raises `battle_end` every tick. The fold already happened;
            // consume the repeat and keep the hold frozen.
            self.battle.end = None;
            return;
        }
        self.battle.departing_step = self.battle_frame_step();
        // A battle that ran the end-of-battle presentation credited its
        // rewards on the results frame (`world::battle::victory`); a direct
        // caller (the runner path, tests) credits them here and arms the
        // aging spoils window instead.
        // A Muscle Dome leg returns to the arena: the exit selector
        // `FUN_80046A20` stores mode `0x18` for a word carrying `0x100`
        // (`0x80046E50`) instead of the field's `0x2`, so the field's
        // back-from-battle arm (`FUN_8003AEB0`: the story-flag stores, the
        // game-over gate, the escape-clock penalty) never runs for it.
        let dome_leg = self.battle.return_mode == SceneMode::MuscleDome;
        let dome_end = if self.battle.escaped {
            Some(BattleEndCause::Escaped)
        } else {
            self.battle.end
        };
        let loot_done = std::mem::replace(&mut self.battle.loot_applied, false);
        if !loot_done
            && self.battle.end == Some(BattleEndCause::MonsterWipe)
            && let Some(formation) = self.battle.active_formation.clone()
        {
            // The win arm's unspent-item refund, as the results frame runs it.
            self.refund_unacted_items();
            // `apply_battle_loot` borrows the catalog while mutating self, so
            // swap it out and back around the call.
            let catalog = std::mem::take(&mut self.tables.monster_catalog);
            let rewards = self.apply_battle_loot(&formation, &catalog);
            self.tables.monster_catalog = catalog;
            self.battle.last_rewards = Some(rewards);
            // Arm the spoils panel. The numbers were always applied; nothing
            // ever told the player about them. A special battle opens no
            // result window (`0x8004F614`), so it arms none.
            if self.special_battle_word() == 0 {
                self.battle.spoils_frames = Self::SPOILS_BANNER_FRAMES;
            }
        }
        // The spoils are paid: hand the scene's monsters back their catalog
        // entries and drop any pack boss staging.
        self.expansion_end_battle();
        self.run_rules_end_battle();
        self.battle.victory = None;
        self.battle.end_read = None;
        // The fade actor dies with the battle scene: the held black of the
        // exit / escape template (`holds_at_end`) comes down here, never in
        // the world tick. A wipe to the title keeps it: the screen stays
        // black from the exit fade to the title's first frame (a PCSX-Redux
        // film of a wipe reads luma `0` on every frame of modes `2` and
        // `0x16`), and the hold's frozen frame is under it until
        // [`Self::resolve_game_over_hold`].
        let exit_fade = self.presentation.fade.take();
        self.presentation.module_fades.clear();
        self.presentation.menu_return_lift = None;
        self.presentation.module_fades_next_pass.clear();
        self.battle.entry_fade = None;
        self.casting.module_pres = Default::default();
        // MAIN INIT's back-from-battle flag stores, run for every ending: the
        // party-survived bit `DAT_8007BD60 & 0x80` is clear only after a
        // party wipe, so every other end - a monster wipe, an escape, a
        // scripted stage exit - raises story flag 1, the outcome a scene
        // script tests after the fight; a wipe clears it. Flag 0 (the
        // scripted-loss latch) is consumed either way, and a wipe without it
        // is the game over. `wipe_to_title` is `true` only on that arm; a
        // wipe under the latch takes the ordinary field return below.
        let survived = self.battle.end != Some(BattleEndCause::PartyWipe);
        // A Boss Rush stage's fight moves the run on.
        self.boss_rush_battle_finished(self.battle.end == Some(BattleEndCause::MonsterWipe));
        let wipe_to_title = !dome_leg && {
            let ret = legaia_engine_battle::battle_return_flags::apply_battle_return_flags(
                &mut WorldFlagBank(self),
                survived,
            );
            ret.game_over
        };
        if wipe_to_title {
            self.game_over = true;
            // An ironman run's save goes with the party.
            self.run_rules_party_fell();
        }
        // The same arm takes twenty seconds off a running escape clock
        // (`0x8003B62C..0x8003B648`), on every arm of it.
        if !dome_leg {
            self.battle.escape_timer.field_return_penalty();
        }
        // An active expansion pack's battle objectives and challenge read
        // the outcome while the formation is still seated.
        self.expansion_battle_ended();
        self.battle.active_formation = None;
        self.battle.end = None;
        // Drop the battle seat anchors - the next battle's setup re-seats
        // the actors and the first locomotion tick re-seeds the pair
        // (`World::tick_battle_locomotion`).
        for a in self.actors.iter_mut() {
            a.battle.seat = None;
            a.battle.seat_height = None;
            a.battle.seat_held = false;
        }
        // The monster seats' ailments die with their combatants: retail builds
        // each battle's monster actors afresh, and the tracker is indexed by
        // slot, so a status left here would land on the next battle's monster
        // in the same slot.
        for slot in
            self.party.party_count..legaia_engine_battle_vm::battle_action::ACTOR_SLOTS as u8
        {
            self.battle.status_effects.drop_slot(slot);
        }
        self.battle_exit_party_reset();
        self.battle.escaped = false;
        self.battle.stage_fled = false;
        self.battle.flee_halted = 0;
        self.battle.no_escape = false;
        self.battle.scripted_fight = false;
        self.battle.guarding = [false; 3];
        if wipe_to_title {
            // Retail's wipe hand-off never resumes the field track. The score
            // plays on into the load behind the exit: the field init ramps the
            // battle source down, the wipe arm stops the field source
            // (`jal 0x800266E0(0x8007052C)` at `0x8003B5EC`) and the CARD INIT
            // closes both, each on its own vsync of the hold, which the
            // session's hold steps (`BootSession::step_party_wipe_hold`). Drop
            // the swap bookkeeping so nothing later starts the field track.
            self.audio.wipe_on_battle_source = std::mem::take(&mut self.audio.battle_bgm_active);
            self.audio.field_bgm_resume = None;
        } else {
            // Restore the field track stashed at encounter start (cross-fades
            // back from the battle music). No-op if no swap was active.
            self.restore_field_bgm();
        }
        // Revert any lingering buff deltas so the per-slot scalars return to
        // base, then drop the trackers + captured-id log (a new battle re-inits
        // these).
        let buffs = std::mem::take(&mut self.battle.buffs);
        for b in buffs {
            self.battle
                .add_to_buff_scalar(b.slot, b.stat, -b.applied_delta);
        }
        // Revert any Fury Boost AP-gauge extension (class-5 item) and clear the
        // per-slot flags, so the next battle starts from the base gauge.
        for idx in 0..self.battle.ap_gauges.len() {
            if let Some(delta) = self.battle.fury_boost[idx].take() {
                let gauge = &mut self.battle.ap_gauges[idx];
                gauge.base_ap = gauge.base_ap.saturating_sub(delta);
                gauge.current_ap = gauge.current_ap.min(gauge.ceiling());
                // ... and the `+0x1F9` flag the round boundary reads.
                if let Some(a) = self.actors.get_mut(idx) {
                    a.battle.spirit_shield = 0;
                }
            }
        }
        // Bank any captured Seru into learning progress (drains battle_captures).
        self.resolve_captures();
        // Drop any open command / item / spell session - they belong to the
        // finished battle.
        self.battle.command = None;
        self.battle.item_menu = None;
        self.battle.spell_menu = None;
        self.battle.arts_menu = None;
        self.battle.arts_input = None;
        self.battle.arts_list_window = None;
        // Stale damage popups + sound cues must not bleed into the next
        // encounter / field.
        self.battle.hit_fx.clear();
        self.battle.hit_events.clear();
        self.audio.battle_sfx_cues.clear();
        self.battle.clut_stages.clear();
        self.battle.effect_spawns.clear();
        self.audio.battle_shout_cues.clear();
        // Every battle effect dies with the battle: retail's mode switch back
        // to the field resets the whole actor pool (`FUN_8001E1B4`), and the
        // `efect.dat` walker is battle-overlay code. A wipe to the title holds
        // the frozen battle frame, so its effects come down with the hold
        // instead ([`Self::resolve_game_over_hold`]).
        if !wipe_to_title {
            self.teardown_battle_effects();
        }
        // Post-battle grace + suppression on the session.
        self.end_encounter_battle();
        // Persist the battle's party HP / MP into the roster records BEFORE the
        // field actor table is restored. The battle mutates the `BattleActor`
        // mirrors on `self.actors`, and the restore below overwrites the whole
        // table with the pre-battle clone - so without this every fight ended
        // with the party back at full health and a party wipe was unobservable.
        // `persist_battle_party_hp` is the party-band-scoped sibling of
        // `save_party` - scoped precisely because the actor slots past the
        // party band are monsters while a battle is up.
        self.persist_battle_party_hp();
        if wipe_to_title {
            // Defer the field restore: the scene stays in Battle mode with
            // the battle actor table live, so hosts hold the final battle
            // frame through the game-over hand-off (retail freezes the wipe
            // frame while mode 22 CARD INIT streams the menu overlay off the
            // disc). `resolve_game_over_hold` performs the restore when the
            // host's `GameOverSession` resolves.
            self.game_over_hold = true;
            self.presentation.fade = exit_fade;
            return;
        }
        // Restore the field actor table captured at the transition, then push
        // the just-persisted HP / MP back onto the restored party actors so the
        // field-side mirrors agree with the records (the clone carries the
        // pre-battle values).
        if let Some(active) = self.battle.battle_party_restore.take() {
            self.party.active_party = active;
        }
        if let Some(ret) = self.field_return.take() {
            self.actors = ret.actors;
            self.player_actor_slot = ret.player_actor_slot;
            self.party.party_count = ret.party_count;
            // Retail's scene setup reruns the aggregator on the way back
            // (`jal 0x80042558` at `0x8003B2B8`), which is what carries a
            // level-up's base gains into the live window under the worn boosts.
            self.refresh_party_ability_bits();
            self.resync_party_actors_from_roster();
        }
        // Return to the mode the battle was entered from (the field for a
        // field encounter, the overworld for a world-map encounter), then
        // reset the latch so a subsequent direct `enter_battle` defaults back
        // to the field.
        self.mode = self.battle.return_mode;
        // The pacer's step byte stays where this pass has it: neither the
        // teardown nor the field init writes it (`World::open_on_battle_step`).
        self.clock.carried_frame_step = (self.toggles.battle_sm_frame_cadence
            && matches!(self.mode, SceneMode::Field | SceneMode::WorldMap))
        .then(|| self.battle_frame_step());
        self.battle.return_mode = SceneMode::Field;
        // Reset step tracking so the post-battle position doesn't count as a
        // step on the next field tick.
        self.terrain.step_tile = None;
        if dome_leg {
            self.finish_muscle_battle_leg(dome_end);
        }
        // The field init the battle exit re-enters (`FUN_801D6704`) re-centres
        // the camera window on the saved player tile on the back-from-battle
        // word (`_DAT_8007B8B8 == 2`, `0x801D6E0C..0x801D6ECC`, `FUN_80017DD4`
        // at `pos >> 7`) after its unconditional camera reset `FUN_80025C24`
        // (`0x801D698C`). The window half is the world's; the camera half is
        // the host camera's, which takes the latch in
        // `frame_step::camera_after_world_tick`.
        if matches!(self.mode, SceneMode::Field | SceneMode::WorldMap) {
            self.seat_warp_field_return();
        }
    }

    /// The MAN loader's work on the back-from-battle entry that the engine's
    /// resident field does not get for free, ahead of the scene system
    /// script's re-install (the host reloads `P1[0]` on the same return,
    /// retail's `FUN_8003AB2C` at `0x8003BAD8`):
    ///
    /// - the live floor ladder re-seated from the MAN header
    ///   (`0x8003AF58..0x8003AF74`, sixteen negated words), so an oscillator
    ///   the script re-arms seeds its rest height off the header rung and not
    ///   off wherever the last one left it. The header is the **shipped**
    ///   one: the return decodes the MAN afresh into its buffer
    ///   (`FUN_8001F05C`'s MAN arm, ahead of the loader), so a `4C 9E`
    ///   install, which also rewrites the resident header, is gone with it
    ///   and the MAN-header copy the camera composer reads is the shipped
    ///   ladder again until the system script installs anew;
    /// - the inlined `FUN_8003CF40` sweeps that run on every MAN load, the
    ///   battle return included (`0x8003B374..0x8003B43C`, ahead of the
    ///   `_DAT_8007B8B8 == 2` branch at `0x8003B510`): the floor-ladder
    ///   oscillators (`LAB_801DA930`) and the camera-register ramps
    ///   (`FUN_80037018`). The camera movers' sweep is the host camera's
    ///   field-return reset.
    ///
    /// A `tunnelc` capture across a fight (`captures/w52-G/tunnelc_return`)
    /// shows all three: three live oscillators before, the rungs at the MAN
    /// header's values and the three retired at the sweeps' end, three fresh
    /// ones live once the system install has run, and the rungs moving again
    /// on the field. Without the sweeps the engine kept the old oscillators
    /// beside the re-installed ones, one more set per fight. Captures on
    /// `jou` and `jouinb` (`captures/w53-E/jou_return`, `jouinb_return`),
    /// whose system scripts install a ladder off the shipped one, log the
    /// MAN decode on the return, the resident header back at the shipped
    /// words when the loader runs, the rungs at those words through the
    /// fade, and the install back on the field's first vsyncs.
    ///
    /// PORT: FUN_8003AEB0 (`0x8003AF58..0x8003AF74`, `0x8003B3AC..0x8003B43C` on the back-from-battle entry)
    pub fn battle_return_man_sweeps(&mut self) {
        self.terrain.floor_height_lut = self.terrain.floor_height_lut_header;
        self.terrain.floor_height_lut_static = self.terrain.floor_height_lut_header;
        self.terrain.floor_tier_bobs.clear();
        self.camera.register_ramps.clear();
    }

    /// What the field init's warp arm (`_DAT_8007B8B8 == 2`) leaves on a
    /// field the engine kept resident under a fight or a minigame: retail
    /// re-enters MAIN INIT on both returns and reloads the scene, the engine
    /// restores it, and these are the pieces of that reload the engine does
    /// not get for free.
    ///
    /// - The camera window re-centred on the saved player tile
    ///   (`FUN_80017DD4` at `pos >> 7`, `0x801D6E0C..0x801D6ECC`) after the
    ///   unconditional camera reset `FUN_80025C24` (`0x801D698C`); the window
    ///   is the world's, the camera half is the host camera's, which takes
    ///   the latch in `frame_step::camera_after_world_tick`.
    /// - The MAN installer's tail: the post-load pad hold and the entry fade
    ///   (`FUN_8003ADAC`).
    /// - The camera offset back at `0`: the MAN load the initialiser calls
    ///   zeroes it on this entry too (`0x8003B4B0`). The engine's ease walked the accumulator on whatever stood in the player's slot
    ///   while the field was away.
    /// - The screen's colour tween gone: the initialiser's teardown sweep
    ///   retires every `0x801DDC20` actor on this entry (`FUN_801D7518`,
    ///   called at `0x801D6D10..0x801D6D58` under `_DAT_8007B8B8 == 2`) and
    ///   the MAN loader clears the latch that names it (`sw zero,-0x49D4`
    ///   at `0x8003B45C`). A fishing door fades out on a tween that holds
    ///   forever (`34 01 FF FF FF 28`) and its script never takes it back;
    ///   a scene that wants a grade has its entry script install one again.
    /// - The morph-weight actors (`FUN_8002174C`) gone in the same sweep
    ///   (`0x801D759C..0x801D75B4`): the entry script's `4C D8` ops stand up
    ///   a new set at the rest pose, where a set kept across the fight blends
    ///   the same models a second time.
    /// - Script counter 3 holding the winnings tally: the MAN loader's warp
    ///   arm opens with `lhu v1,0x300(a0)` / `sh v1,0x6466(v0)`
    ///   (`0x8003B524..0x8003B52C`), `_DAT_80084440` into `0x801C6466`. It is
    ///   what the Muscle Dome's lobby prints as the tokens won (escape
    ///   `0xCE 0x0E`).
    /// - The arrival facing: the same arm copies the player's own heading
    ///   into `_DAT_80073EFC` (`lh v1,0x26(a0)` / `sw v1,0x3efc(v0)`,
    ///   `0x8003B628..0x8003B638`), beside the position it returns to, so
    ///   the entry script's `4C 3A` hands the player back facing the way
    ///   they stood ([`Self::store_arrival_facing_from_player`]).
    ///
    /// - The player's clip base, bank and rate at the loader's idle values
    ///   ([`Self::rest_player_clip`]) and his scale `+0x72` back at `0x1000`.
    ///   The object itself is the one that went away: the field's actor
    ///   block is parked in VRAM on the way out (`FUN_80016230`,
    ///   `0x800163E0..0x80016430`) and copied back at `0x801D69FC..0x801D6A48`,
    ///   and the warp arm jumps over the player's spawn (`0x801D6D00`).
    /// - The encounter step counter's top-up
    ///   ([`Self::top_up_encounter_step_counter`]): the system-script
    ///   installer runs it on this entry as on a door's, so a counter below
    ///   487 gains half a reroll and spends two `rand()` draws. Owed here and
    ///   paid at the head of the install slice, part-way into the load.
    /// - The globals every entry resets ([`Self::reset_field_init_globals`])
    ///   and the scene control block (`jal 0x8003A024` at `0x8003AFA0`).
    /// - The walls and the stair records of the shipped `.MAP`, which MAIN
    ///   INIT reads again on both arms (`jal 0x8001F7C0` at `0x801D6AE8`):
    ///   what a script painted (`4C 7x`, `4C 83`) stands only where the
    ///   entry script paints it again.
    ///
    /// REF: FUN_801D6704, FUN_801D7518, FUN_8003AB2C, FUN_8003ADAC, FUN_8003AEB0
    pub(in crate::world) fn seat_warp_field_return(&mut self) {
        self.reset_field_init_globals();
        self.reset_scene_control_block();
        self.terrain.reload_map_edits();
        // The loader's ladder and sweeps come ahead of the window re-centre
        // below (`jal 0x8003AEB0` at `0x801D6DA8`, `0x801D6E0C..0x801D6ECC`),
        // so the scenery the re-centre stands up is on the shipped ladder.
        self.battle_return_man_sweeps();
        self.rest_player_clip();
        if let Some(actor) = self
            .player_actor_slot
            .and_then(|slot| self.actors.get_mut(usize::from(slot)))
        {
            actor.move_state.field_72 = 0x1000;
        }
        self.store_arrival_facing_from_player();
        self.field_vm.slot_table[3] = self.minigames.winnings as i16;
        for handler in [
            legaia_engine_field::actor_handler::ActorHandler::ColourTween,
            legaia_engine_field::actor_handler::ActorHandler::MorphWeights,
        ] {
            self.retire_actors_by_handler(handler);
        }
        self.presentation.effect_tween_slot = None;
        self.recentre_field_window_on_player();
        self.battle.field_camera_reseat = true;
        // The system script's re-install (`jal 0x8003AB2C` at `0x8003BAD8`)
        // comes just ahead of the installer's tail (`0x8003BAE0`), its draws
        // with the script's first slice (`World::run_entry_script_install_slice`).
        self.encounters.return_top_up_owed = true;
        self.seat_map_install_tail();
        self.camera.offset_ease = legaia_engine_field::camera_ease::CAMERA_OFFSET_EASE_SEED;
        self.camera.ease_prev_yz = None;
    }

    /// The globals the field init puts back on **every** entry, a door's cold
    /// one and the warp arm a battle, a minigame or a movie returns through
    /// alike, ahead of the scene's entry script:
    ///
    /// - The transient flag word `0x1F800394`, stored whole from the mode
    ///   descriptor (`FUN_8001DCF8` at `0x8001E17C`, called with the mode at
    ///   `0x801D695C`). Every bit a script raised with op `0x2E` goes with
    ///   it: the pause-menu lock, the camera hold and locked ease, the
    ///   same-tile re-poll. The descriptor's own low bits (`0x80A` for MAIN
    ///   INIT) are not modelled and read `0`.
    /// - The fog sheets' multiply colour `_DAT_8007BCB8..BA` at the neutral
    ///   `0x80` (`0x801D69E0..0x801D69F0`; the loader's cold arm stores it
    ///   again at `0x8003B67C`). A scene that opens dimmed says so in its
    ///   own entry script.
    /// - The draw environments' clear colour at black
    ///   (`0x8003B470..0x8003B48C`).
    /// - The field light's angle trio and back colour
    ///   (`0x8003B4B4..0x8003B4D8`).
    /// - The full-screen ripple's scale and step (`0x8003B4E0..0x8003B4E8`),
    ///   its ramps with the actor pool they live in.
    /// - The battle sound set and the sound flags' uncommitted-start bit
    ///   (`0x8003B4F8`, the `& -0x1A` at `0x8003B4FC`).
    /// - The frame-step floor `DAT_8007B9D8` at `2`, a world map's included
    ///   (`0x801D6990`). The adaptive resolver
    ///   (`World::resolve_frame_step`) can only raise the step over it. On a
    ///   world map it does: a walked map frame costs more than two fields
    ///   (`551..671` hblanks on `map01..map03`, past the `0x1FE` rung), so
    ///   the measured step there is `3`, while a scripted shot of the same
    ///   map can cost less (the opening's pan over `map01` reads `406..457`
    ///   and runs at `2`).
    ///
    /// REF: FUN_8001DCF8, FUN_801D6704, FUN_8003AEB0, FUN_80016B6C
    pub fn reset_field_init_globals(&mut self) {
        self.clock.frame_step_floor = 2;
        self.flags.story_flags = 0;
        self.presentation.tint = None;
        self.presentation.clear_rgb = [0; 3];
        self.presentation.clear_ramp = None;
        self.presentation.field_light = legaia_render_kernels::field_light::FieldLight::SCENE_LOAD;
        self.field_ripple.reset();
        self.audio.sound_set_before_reset = std::mem::take(&mut self.audio.battle_sound_set);
        self.audio.start_pending_commit = false;
    }

    /// Take the battle exit's camera re-seat latch
    /// ([`legaia_engine_battle_loop::battle_state::BattleState::field_camera_reseat`]): `true` once per
    /// return to the field or the overworld, on the tick
    /// [`Self::finish_battle`] restored it.
    pub fn take_field_camera_reseat(&mut self) -> bool {
        std::mem::take(&mut self.battle.field_camera_reseat)
    }

    /// Complete the field restore [`Self::finish_battle`]'s party-wipe arm
    /// deferred ([`Self::game_over_hold`]): restore the field actor snapshot,
    /// flip the scene mode back to the battle's entry mode, and reset step
    /// tracking. Hosts call this when their `GameOverSession` resolves
    /// (before handing the screen to the title session) so a subsequent
    /// Continue / New Game starts from a consistent field-shaped world.
    /// No-op when no hold is pending.
    pub fn resolve_game_over_hold(&mut self) {
        if !self.game_over_hold {
            return;
        }
        self.game_over_hold = false;
        self.presentation.fade = None;
        if let Some(active) = self.battle.battle_party_restore.take() {
            self.party.active_party = active;
        }
        self.teardown_battle_effects();
        if let Some(ret) = self.field_return.take() {
            self.actors = ret.actors;
            self.player_actor_slot = ret.player_actor_slot;
            self.party.party_count = ret.party_count;
            // Retail's scene setup reruns the aggregator on the way back
            // (`jal 0x80042558` at `0x8003B2B8`), which is what carries a
            // level-up's base gains into the live window under the worn boosts.
            self.refresh_party_ability_bits();
            self.resync_party_actors_from_roster();
        }
        self.mode = self.battle.return_mode;
        self.battle.return_mode = SceneMode::Field;
        self.terrain.step_tile = None;
    }

    /// Abandon a battle that is still live when the world is sent somewhere
    /// else - a scene load, a New Game - without it having ended.
    ///
    /// Retail has no such path: the battle overlay leaves only through its
    /// exit (MAIN INIT's back-from-battle arm, [`Self::finish_battle`]). The
    /// port's hosts can (a scene picker, a debug seat, a test driving several
    /// fights on one runtime), and a battle left up carried its results
    /// sequencer, command sessions and field snapshot into whatever came
    /// next. This drops them with no outcome: no loot, no story-flag stores,
    /// no HP persisted - the fight did not happen. A pending game-over hold
    /// resolves first, which is the same field restore. With no battle live it
    /// drops only what a fight still in its intro had set aside for its entry.
    pub fn abandon_live_battle(&mut self) {
        // A fight that was still in its intro goes too: what the intro holds
        // for the battle's entry is that fight's.
        self.audio.bgm_keyed_off_for_intro = false;
        self.battle.intro_completion_style = None;
        if self.game_over_hold {
            self.resolve_game_over_hold();
        }
        if !matches!(self.mode, SceneMode::Battle) && self.battle.victory.is_none() {
            return;
        }
        self.battle.victory = None;
        self.battle.end_read = None;
        self.battle.end = None;
        self.battle.loot_applied = false;
        // What the fight inflicted goes with it, on both sides.
        self.adopt_record_statuses();
        self.expansion_end_battle();
        self.run_rules_end_battle();
        self.battle.spoils_frames = 0;
        self.battle.result_windows_glide = None;
        self.battle.inflight_seed = None;
        self.battle.inflight_art_seed = None;
        self.battle.formation_seed = None;
        self.battle.art_seed_ra_seru = false;
        self.battle.active_formation = None;
        self.battle.command = None;
        self.battle.item_menu = None;
        self.battle.spell_menu = None;
        self.battle.arts_menu = None;
        self.battle.arts_input = None;
        self.battle.arts_list_window = None;
        self.battle.hit_fx.clear();
        self.battle.hit_events.clear();
        self.battle.clut_stages.clear();
        self.battle.effect_spawns.clear();
        self.audio.battle_sfx_cues.clear();
        self.audio.battle_shout_cues.clear();
        // The swap goes with the fight, and so does the battle track's claim
        // on `current_bgm`: the word names the field's own track again (what
        // the swap stashed). Left naming the battle track, the next fight's
        // swap read it as already sounding (`current_bgm == Some(battle)`)
        // and only re-attached a track the scene load had stopped - every
        // showcase relaunch after the first fought in silence.
        if std::mem::take(&mut self.audio.battle_bgm_active) {
            self.audio.current_bgm = self.audio.field_bgm_resume;
        }
        self.audio.field_bgm_resume = None;
        self.audio.bgm_keyed_off_for_intro = false;
        // The fight's CD-XA clip goes with it. Its drive word gates the next
        // fight's side-band reads (`tick_sideband_token`) and is counted down
        // only by battle ticks, so a clip cut off mid-cast - a showcase
        // relaunch abandoning a summon's line - held the next fight's cast in
        // `QueuedFromMenu` for the rest of that line, tens of seconds. Retail
        // has no abandon; its exit's stream loads stop the drive
        // (`FUN_8003ED04`), which is what this models.
        self.audio.battle_xa_busy_frames = 0;
        self.audio.battle_xa_load_frames = 0;
        self.audio.battle_xa_load_short = 0;
        self.audio.battle_xa_retail_left = 0;
        self.audio.battle_xa_frame_load = false;
        self.audio.battle_xa_poll_load = false;
        self.audio.battle_xa_cue_frame = None;
        self.audio.battle_xa_poll_wait = None;
        self.casting.sideband_read_left = None;
        self.presentation.fade = None;
        self.presentation.module_fades.clear();
        self.presentation.module_fades_next_pass.clear();
        self.battle.entry_fade = None;
        self.casting.module_pres = Default::default();
        let buffs = std::mem::take(&mut self.battle.buffs);
        for b in buffs {
            self.battle
                .add_to_buff_scalar(b.slot, b.stat, -b.applied_delta);
        }
        self.teardown_battle_effects();
        if let Some(active) = self.battle.battle_party_restore.take() {
            self.party.active_party = active;
        }
        if let Some(ret) = self.field_return.take() {
            self.actors = ret.actors;
            self.player_actor_slot = ret.player_actor_slot;
            self.party.party_count = ret.party_count;
            // Retail's scene setup reruns the aggregator on the way back
            // (`jal 0x80042558` at `0x8003B2B8`), which is what carries a
            // level-up's base gains into the live window under the worn boosts.
            self.refresh_party_ability_bits();
            self.resync_party_actors_from_roster();
        }
        for a in self.actors.iter_mut() {
            a.battle.seat = None;
            a.battle.seat_height = None;
            a.battle.seat_held = false;
        }
        if self.battle.return_mode == SceneMode::MuscleDome {
            // An abandoned dome leg leaves the arena with its leg undecided;
            // the arena's own exit reports it.
            self.minigames.muscle_leg_in_battle = false;
            self.minigames.muscle_leg_ran = false;
            self.battle.special_word = 0;
            if let Some(id) = self.minigames.muscle_saved_map_id.take() {
                self.battle.map_id = id;
            }
        }
        self.mode = self.battle.return_mode;
        self.battle.return_mode = SceneMode::Field;
        self.terrain.step_tile = None;
    }

    /// Active enemy actors in the current battle as `(actor_index,
    /// monster_id, seat)`, where `seat` is the 0-based monster seat (the
    /// actor index past the party). Empty unless the world is in
    /// [`SceneMode::Battle`].
    ///
    /// The seat is not the texture slot: repeated species share one, and
    /// slots follow the ids, not the seats - see
    /// [`Self::battle_monster_texture_slots`], which a renderer feeds to
    /// `legaia_actor_formats::monster_archive::MonsterMesh::battle_render_mesh`.
    pub fn battle_monster_slots(&self) -> Vec<(usize, u16, u8)> {
        if !matches!(self.mode, SceneMode::Battle) {
            return Vec::new();
        }
        let first_monster = self.party.party_count as usize;
        self.actors
            .iter()
            .enumerate()
            .filter_map(|(idx, a)| {
                let id = a.battle_monster_id?;
                let slot = idx.checked_sub(first_monster)? as u8;
                Some((idx, id, slot))
            })
            .collect()
    }

    /// Active enemy actors as `(actor_index, monster_id, texture_slot)`: the
    /// battle texture slot each monster's pool is uploaded into, the rank of
    /// its id among the formation's distinct ids
    /// ([`legaia_engine_battle::battle_party_form::monster_texture_slots`],
    /// retail's loader `FUN_800542C8`). Keyed by seat, a formation's third
    /// seat took slot `2`, which every summon creature's pool overwrites
    /// (`FUN_801F19EC`), so a Seru cast in a `[Worm, Pump Bat, Pump Bat]`
    /// fight repainted the second Pump Bat in the creature's texture (#599).
    /// A renderer uses this to bridge each decoded monster mesh into its
    /// draw list: the engine itself never loads the archive, so the actor
    /// only carries the id - the host resolves it to a mesh.
    pub fn battle_monster_texture_slots(&self) -> Vec<(usize, u16, u8)> {
        let seats = self.battle_monster_slots();
        let ids: Vec<u16> = seats.iter().map(|&(_, id, _)| id).collect();
        let slots = legaia_engine_battle::battle_party_form::monster_texture_slots(&ids);
        seats
            .into_iter()
            .zip(slots)
            .map(|((actor, id, _), slot)| (actor, id, slot))
            .collect()
    }
}

impl World {
    /// MAIN INIT's warp-arm flag stores for a field return that is not a
    /// battle's end: the mode-24 minigame exit `FUN_80026018` and the STR
    /// overlay's resume arm both store the field-entry word `2` and raise the
    /// party-survived bit `DAT_8007BD60 |= 0x80` (`0x800260A4..0x800260AC`,
    /// `0x801CEA90..0x801CEA94` in PROT 0970) before they hand back, so
    /// `FUN_8003AEB0` runs the same stores a won fight gets: clear flag 14,
    /// clear 29 / 30 under flag 28 (the Rogue's Tower water flags), set
    /// flag 1, clear flag 0. The survived arm never reaches the game over.
    // PORT: FUN_8003AEB0 (`0x8003B518..0x8003B60C`, the warp arm reached from
    //       FUN_80026018 and PROT 0970's resume arm)
    pub fn apply_warp_return_flags(&mut self) {
        let _ = legaia_engine_battle::battle_return_flags::apply_battle_return_flags(
            &mut WorldFlagBank(self),
            true,
        );
    }
}

/// The world's system-flag bank as the back-from-battle arm sees it
/// (`DAT_80085758`, MSB-first).
struct WorldFlagBank<'a>(&'a mut World);

impl legaia_engine_battle::battle_return_flags::FlagBank for WorldFlagBank<'_> {
    fn test(&self, idx: u16) -> bool {
        self.0.system_flag_test(idx)
    }
    fn set(&mut self, idx: u16) {
        self.0.system_flag_set(idx);
    }
    fn clear(&mut self, idx: u16) {
        self.0.system_flag_clear(idx);
    }
}

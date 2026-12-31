//! The battle-action SM's `BattleActionHost` bridge (`BattleHostImpl`).

use super::*;

// --- battle action host ----------------------------------------------------

pub(in crate::world) struct BattleHostImpl<'a> {
    pub(in crate::world) world: &'a mut World,
}

impl<'a> BattleActionHost for BattleHostImpl<'a> {
    fn spell_table_class(&self, id: u8) -> u8 {
        self.world.spell_table_class(id).unwrap_or(0x14)
    }

    // PORT: FUN_801E93C8 (`0x801E9458..0x801E94A4`, the monster arm's record read)
    fn staged_art_record_flag(&self, monster_slot: u8, action_id: u8) -> u8 {
        self.world
            .actors
            .get(usize::from(monster_slot))
            .and_then(|a| a.battle_action_clips.as_ref())
            .and_then(|clips| clips.get(usize::from(action_id)))
            .and_then(|c| c.as_ref())
            .and_then(|c| c.entry_solo_flag())
            .unwrap_or(0)
    }

    fn display_tick(&self) -> u64 {
        self.world.clock.display_frames
    }

    /// `0x64`'s roll, on the pass the arm runs: the outcome, the flee count
    /// and the party's run staging with the camera's escape shot.
    /// REF: FUN_801E791C
    fn roll_escape(&mut self) -> Option<bool> {
        let escaped = self.world.roll_battle_escape();
        if escaped {
            self.world.count_battle_escape();
            self.world.stage_party_flee(false);
        }
        // The outcome line the same pass raises reads it off the world's
        // context (`World::run_message_text`), which the step's own copy
        // replaces when it returns.
        self.world.battle_ctx.absorbed_seru = u8::from(escaped);
        Some(escaped)
    }

    fn battle_frame(&self) -> u64 {
        self.world.battle_frame_id()
    }

    /// `DAT_1F800393`: with the SM on retail's cadence it runs one pass a
    /// battle frame ([`World::battle_sm_pass_due`]) and its timers drain by
    /// the frame step; on the per-vsync cadence by one.
    fn frame_dt(&self) -> i16 {
        self.world.battle_sm_frame_dt()
    }

    fn actor(&self, slot: u8) -> Option<&BattleActor> {
        self.world.actors.get(slot as usize).map(|a| &a.battle)
    }
    fn actor_mut(&mut self, slot: u8) -> Option<&mut BattleActor> {
        self.world
            .actors
            .get_mut(slot as usize)
            .map(|a| &mut a.battle)
    }
    /// The engine plays hit reactions on a side channel beside the action
    /// channel's `current_anim`; retail commits both through `+0x1D9`, so
    /// the hold reads the merged id ([`World::battle_current_anim`]). The
    /// node test is the camera's (`battle_cam_inputs`'s `node_gone`).
    fn reaction_hold_view(&self, slot: u8) -> Option<(u8, bool)> {
        let a = self.world.actors.get(usize::from(slot))?;
        if !a.active {
            return Some((0, false));
        }
        let gone = a.battle.render_flag
            == legaia_engine_battle_vm::battle_formulas::STATE_DEFEAT_FADE
            && a.battle.render_color & 0x00FF_FFFF == 0;
        // Engine choice: a target whose animation rate `+0x21D` is `0` is
        // frozen - a starter commit stopped every slot - and its clip cannot
        // advance until the Done band restores the rates, which is past this
        // hold. Waiting on it would park the action forever; a queue that
        // reaches `0x20` with a non-acting slot still frozen is one an art
        // commit would have thawed in retail.
        if a.battle.anim_rate.get() == 0 {
            return Some((0, !gone));
        }
        Some((self.world.battle_current_anim(usize::from(slot)), !gone))
    }
    /// A victim's hit reaction holds the magic band's exit: retail's census
    /// reads `+0x1D9` (`0x801E0A70`), where the reaction commits. A frozen
    /// seat reads idle, as in [`Self::reaction_hold_view`].
    fn census_clip(&self, slot: u8) -> u8 {
        let Some(a) = self.world.actors.get(usize::from(slot)) else {
            return 0;
        };
        if a.battle.anim_rate.get() == 0 {
            return 0;
        }
        self.world.battle_current_anim(usize::from(slot))
    }
    /// The clip is the merged id [`Self::reaction_hold_view`] reads, frozen
    /// slots included. A downed party seat holds the engine's defeat pose
    /// rather than entry `8`, so one with no reaction left to play reads as
    /// the down clip - the seat the cast band's settle waits (`chain_seat_settled`)
    /// call downed. The prim word is the colour word, which a monster's
    /// defeat fade walks to `0`.
    fn capture_settle_view(
        &self,
        slot: u8,
    ) -> Option<legaia_engine_battle_vm::battle_action::CaptureSettleSeat> {
        let a = self.world.actors.get(usize::from(slot))?;
        if !a.active {
            return None;
        }
        let alive = a.battle.hp != 0;
        let mut clip = if a.battle.anim_rate.get() == 0 {
            0
        } else {
            self.world.battle_current_anim(usize::from(slot))
        };
        let party_seat = a.battle_monster_id.is_none();
        if !alive && party_seat && a.battle_reaction.is_none() {
            clip = legaia_engine_battle_vm::battle_action::CAPTURE_SETTLE_DOWN_CLIP;
        }
        Some(legaia_engine_battle_vm::battle_action::CaptureSettleSeat {
            clip,
            alive,
            prim_zero: a.battle.render_color == 0,
        })
    }
    fn rng(&mut self) -> u32 {
        // Every draw the state machine takes is a retail `jal 0x80056798`.
        self.world.next_rand()
    }
    /// `_DAT_8007B874`, the newly-pressed mask the retail pad pump writes
    /// (`legaia_engine_system::retail_pad::RetailPadState::pressed`). Only
    /// tested for zero, so the pump's raw layout needs no packing here.
    fn pad_word(&self) -> u16 {
        self.world.input.retail_pad().pressed as u16 | self.world.battle.sm_pressed
    }
    /// `_DAT_8007B938`, the same pump's 32-vsync AND window
    /// (`RetailPadState::held_32`), which the banner skip and the failed-run
    /// skip fold into the press.
    fn pad_held_32(&self) -> u16 {
        self.world.input.retail_pad().held_32 as u16
    }
    /// `FUN_8003F2B8(1)`: in state `0x0A` the drive's last command is the
    /// seek-ahead selector's `CdlSeekL` (`World::voice_seek_busy`).
    fn previous_action_cleared(&self, _: u8) -> bool {
        use legaia_engine_battle_vm::battle_action::ActionState as S;
        let pre_action = self.world.battle_ctx.action_state == S::PreActionWait.as_byte();
        self.world.battle.prev_action_cleared
            && !self.world.capture_read_pending()
            && !(pre_action && self.world.voice_seek_busy())
    }
    fn sound_bank_ready(&self, _: u8) -> bool {
        self.world.audio.sound_bank_ready && !self.world.capture_read_pending()
    }
    /// The read `0x32` waits on is the cast's module, so the hold reads the
    /// module image's length off the disc's copy; disc-free, the long read.
    fn summon_invoke_drive_vsyncs(&self, slot: u8) -> u8 {
        use legaia_engine_battle_vm::battle_action as ba;
        if let Some(seat) = self.world.casting.summon_read_seat {
            return seat;
        }
        self.world
            .actors
            .get(usize::from(slot))
            .map(|a| a.battle.params[0])
            .and_then(|spell| self.world.cast_module_for(spell))
            .and_then(|entry| {
                let pool = self.world.casting.effect_pool.as_ref()?;
                Some(pool.module(entry)?.bytes.len())
            })
            .map_or(
                ba::SUMMON_INVOKE_DRIVE_VSYNCS,
                ba::summon_invoke_drive_vsyncs,
            )
    }
    /// The disc spell table's class byte, read off the same
    /// [`legaia_engine_menus::pause_screens::MenuTextTables`] copy the live cast path
    /// classifies capture-class moves from (`World::spell_table_class`).
    ///
    /// `is_capture_spell` is deliberately **not** overridden: the trait's
    /// default derives it from this byte, so the SM's capture route and the
    /// live path's kernel pick cannot disagree about the same record. Without
    /// a disc image there is no table and both answer "not capture", which is
    /// what the port did before this was wired.
    fn spell_class_byte(&self, id: u8) -> Option<u8> {
        self.world.spell_table_class(id)
    }
    /// The MP the engine charges for `id` - **the catalog**, i.e. literally
    /// the number [`World::cast_spell_on_slots`] deducts (`def.mp_cost`),
    /// before the shared ability-bit fold the SM applies on top.
    ///
    /// `World::tables.spell_catalog` is seeded from the user's `SCUS_942.54` at boot
    /// ([`legaia_engine_battle::retail_magic::seru_magic_catalog_from_scus`]), so on a real
    /// disc this *is* the retail `+3` byte; disc-free it is the port's
    /// catalog. Either way there is one price per spell in this engine, and
    /// this is where the state machine reads it.
    ///
    /// A capture-class special the catalog does not carry (Cort's Mystic
    /// Circle `0xB7`) is priced off the same disc record its cast is built
    /// from ([`World::monster_cast_def`]): retail's state `0x28` reads the
    /// `+3` byte for every id, capture route included (`0x801E4500`).
    fn spell_mp_cost(&self, id: u8) -> u8 {
        if let Some(mp) = self.world.expansion_cast_mp(id) {
            return mp;
        }
        if self.world.tables.spell_catalog.get(id).is_some() {
            return self.world.tables.spell_catalog.mp_cost(id);
        }
        self.world.monster_cast_def(id).map_or(0, |d| d.mp_cost)
    }
    fn character_ability_bits(&self, slot: u8) -> u32 {
        let i = slot as usize;
        self.world
            .party
            .character_ability_bits
            .get(i)
            .copied()
            .unwrap_or(0)
    }
    /// The retail range law (`FUN_8004E2F0`), computed from live state -
    /// see `World::battle_range_metric`
    /// (`crate::world::battle::locomotion`). Retail has no range *table* - the
    /// engine's former one was always empty, which short-circuited every
    /// approach state to "already in range"; it is gone.
    fn range_check(&self, attacker: u8, target: u8) -> u16 {
        self.world.battle_range_metric(attacker, target)
    }
    /// Retail's **live** position pair `actor[+0x34]` / `actor[+0x38]`. The
    /// engine keeps it on the actor's move state, where `World::enter_battle`
    /// puts it from [`legaia_engine_battle::battle_seats`] and the locomotion drive
    /// (`World::tick_battle_locomotion`, the root-motion port) plus the
    /// separation pass move it - the same numbers `World::battle_target_rows`
    /// hands the target picker's angular enemy cursor.
    ///
    /// `None` is an unoccupied slot: the actor table holds exactly the seated
    /// combatants, which is what makes it the engine's reading of retail's
    /// roster-byte occupancy gate.
    fn actor_position(&self, slot: u8) -> Option<(i16, i16)> {
        self.world
            .actors
            .get(slot as usize)
            .map(|a| (a.move_state.world_x, a.move_state.world_z))
    }
    /// Mutation half of `actor_position` - the state-`0x16` arrival shove is
    /// its one SM caller.
    fn set_actor_position(&mut self, slot: u8, x: i16, z: i16) {
        if let Some(a) = self.world.actors.get_mut(slot as usize) {
            a.move_state.world_x = x;
            a.move_state.world_z = z;
        }
    }
    fn note_swing_drift(&mut self, slot: u8, dx: i16, dz: i16) {
        let frame = Some(self.world.battle_frame_id());
        let battle = &mut self.world.battle;
        if battle.drift_frame != frame {
            battle.drift_frame = frame;
            battle.drift_nudges.clear();
        }
        battle.drift_nudges.push((usize::from(slot), dx, dz));
    }
    /// The seat (anchor) pair `+0x3C`/`+0x40` - `BattleActor::seat`, seeded
    /// by the first locomotion tick and cleared at battle teardown. Falls
    /// back to the live pair for a not-yet-seeded slot.
    fn actor_anchor(&self, slot: u8) -> Option<(i16, i16)> {
        let a = self.world.actors.get(slot as usize)?;
        Some(
            a.battle
                .seat
                .unwrap_or((a.move_state.world_x, a.move_state.world_z)),
        )
    }
    fn set_actor_anchor(&mut self, slot: u8, x: i16, z: i16) {
        if let Some(a) = self.world.actors.get_mut(slot as usize) {
            a.battle.seat = Some((x, z));
        }
    }
    /// An expansion fight's next wave takes the monster seats before the
    /// wipe ends the battle (`World::expansion_seat_wave`); never without a
    /// pack.
    fn reinforce_monster_wipe(&mut self) -> bool {
        self.world
            .expansion_seat_wave(legaia_engine_expansion::battle_waves::Moment::Wipe)
    }
    fn battle_end(&mut self, cause: BattleEndCause) {
        self.world.battle.end = Some(cause);
        self.world
            .pending_battle_events
            .push(BattleEvent::BattleEnd { cause });
    }
    fn party_count(&self) -> u8 {
        self.world.party.party_count
    }
    /// The formation cell's first byte `DAT_8007BD0C[0]`, which the victory
    /// arm's Songi override reads (`0x801E672C`). A formation id that does
    /// not fit the byte reads as no override.
    fn first_monster_id(&self) -> u8 {
        self.world.formation_slot0_monster_id().unwrap_or(0)
    }
    /// The five equipment ATK bytes battle entry resolved for a party seat
    /// ([`legaia_engine_battle_loop::battle_state::BattleState::equip_atk`]);
    /// monster seats carry none. The fold `FUN_801EC3E4` adds per hit reads
    /// them (`fold_weapon_atk_on_hit`).
    fn equip_attack_bonuses(&self, party_slot: u8) -> [u8; 5] {
        if party_slot >= self.world.party.party_count {
            return [0; 5];
        }
        self.world
            .battle
            .equip_atk
            .get(usize::from(party_slot))
            .copied()
            .unwrap_or([0; 5])
    }
    /// The arena session's word ORed with the battle's own
    /// ([`World::special_battle_word`]) - what the special-battle wipe rule
    /// reads.
    fn special_battle_word(&self) -> u32 {
        self.world.special_battle_word()
    }
    /// The raw `+0x16E` word plus the typed tracker's packed bits
    /// ([`World::raw_status_word`]), so a Rot the tracker holds reaches the
    /// wipe rule's `& 0x38` test.
    fn status_word(&self, slot: u8) -> u16 {
        self.world.raw_status_word(slot)
    }
    /// Retail's wipe scan iterates the seated-count byte's worth of actor
    /// pointers (`*(0x8007BD24)+0` over `0x801C9370`, `0x801E6510..`), and
    /// that count is derived from the present-party list at battle load - a
    /// slot inside it always holds a projected character. The port's
    /// equivalent of "this party slot holds a combatant" is therefore: the
    /// roster projects a record onto the ordinal
    /// ([`World::party_roster_slot`], the mirror of retail's present-party
    /// list at `0x8007BD10`), or the battle mirrors carry a real combatant
    /// (`max_hp > 0`, the synthetic-battle path that stats slots directly).
    /// A stamped-but-hollow slot (no record, `max_hp == 0`) is the port-only
    /// unseeded state the wipe scan must not read as a dead party.
    fn slot_seated(&self, slot: u8) -> bool {
        if slot >= self.world.party.party_count {
            return true;
        }
        self.world
            .party
            .roster
            .members
            .get(self.world.party_roster_slot(slot as usize))
            .is_some()
            || self
                .world
                .actors
                .get(slot as usize)
                .is_some_and(|a| a.battle.max_hp > 0)
    }
    fn pose(&mut self, actor_id: u8, pose: Pose) {
        // `FUN_801D5854`'s invalid-slot guard (`0x801D58C8..0x801D58E8`): a
        // pose `>= 6` for a slot `>= 8` forces pose `9` and scrubs the
        // ghost bits off pool slots `0..=6` (`FUN_801DB9C4`).
        let pose = if actor_id >= 8 && pose as u8 >= 6 {
            let mut words: Vec<u32> = self
                .world
                .actors
                .iter()
                .map(|a| a.battle.flag_word)
                .collect();
            legaia_engine_battle_vm::battle_action::clear_pool_flag_words(&mut words);
            for (a, w) in self.world.actors.iter_mut().zip(words) {
                a.battle.flag_word = w;
            }
            Pose::Defeat
        } else {
            pose
        };
        self.world
            .pending_battle_events
            .push(BattleEvent::Pose { actor_id, pose });
        // Switch the actor's battle animation to the requested pose's action
        // clip (no-op for actors without installed action clips).
        self.world.apply_battle_pose(actor_id as usize, pose as u8);
    }
    fn ui_element(&mut self, effect_id: u8, mode: u8) {
        self.world
            .pending_battle_events
            .push(BattleEvent::UiElement { effect_id, mode });
        // This is retail's HUD screen-element spawner `FUN_801D8DE8(id, mode)`:
        // it seats placement record `0x80076C10 + id * 0x18` as a text / chrome
        // widget (`FUN_8003541C`) and glides it between the record's two seats
        // (`FUN_801DB7B0`). It spawns **no effect script** - its only calls are
        // `FUN_8003541C`, `FUN_801DB7B0`, `FUN_8003563C`, `FUN_80035F04` and the
        // two string helpers, and none of the effect spawner `FUN_801DFDF0`'s
        // callers (`FUN_801DEA50`, `FUN_801E09F8`, `FUN_801E22C8`, SCUS
        // `FUN_8004998C` / `FUN_80047430`) is the action SM. The id is a
        // placement-record index, not an `efect.dat` script id, so routing it
        // into the effect pool played an unrelated script at every HUD raise.
        // Effect scripts reach the pool through `World::route_battle_effect_spawns`.
        //
        // The two message elements keep their line on the world here.
        self.world.message_banner_ui_element(effect_id, mode);
        // The actor / target plates the seed raises glide in from off
        // screen.
        self.world.note_action_plate_raise(effect_id, mode);
    }
    fn counter_ready(&self, slot: u8) -> bool {
        self.world.committed_attack(slot)
    }
    fn begin_counterattack(&mut self, counterer: u8, attacker: u8) -> bool {
        self.world.begin_counterattack(counterer, attacker)
    }
    fn seed_entry(&mut self, actor: u8) {
        // `jal 0x801D99BC` at `0x801E2CF4` wipes the element list on every
        // action's seed, ahead of the category tests: a Run raises no plaque
        // and wipes the last action's all the same. Left standing, a flee's
        // frames were priced for `70` packets retail does not link.
        // REF: FUN_801D99BC
        self.world.battle.drop_closed_action_hud();
        self.world.seed_capture_gauges(actor);
        // `0x801E2CE4..0x801E2CE8`: the shout selector's last pick starts
        // every action over.
        self.world.audio.arts_voice_last_channel =
            legaia_engine_battle::arts_voice_cue::LAST_PICK_NONE;
    }
    fn seed_formation_recentre(&mut self, actor: u8) {
        self.world.seed_battle_formation_recentre(actor);
        self.world
            .pending_battle_events
            .push(BattleEvent::CameraBounds);
    }
    fn pool_position(&self, pool: u8) -> Option<(i16, i16)> {
        self.world.battle_pool_position(pool)
    }
    fn set_pool_position(&mut self, pool: u8, x: i16, z: i16) {
        self.world.set_battle_pool_position(pool, x, z);
    }

    fn monster_action_tags(&self, slot: u8) -> Option<Vec<u8>> {
        self.world.battle_monster_action_tags(slot)
    }

    fn learn_absorbed_seru(&mut self, slot: u8, seru: u8) {
        self.world.learn_absorbed_seru(slot, seru);
    }

    fn monster_size_class(&self, actor_slot: u8) -> u8 {
        // Retail reads `0x801C9348[slot - 3] + 0x1F`. The engine's equivalent
        // is the slot's seated monster id resolved through the catalog; a slot
        // with no monster (party slot, empty slot, or a synthetic catalog with
        // no disc record) yields 0, which clamps to the default framing.
        let Some(id) = self
            .world
            .actors
            .get(actor_slot as usize)
            .and_then(|a| a.battle_monster_id)
        else {
            return 0;
        };
        self.world
            .tables
            .monster_catalog
            .get(id)
            .map_or(0, |def| def.size_class)
    }
    fn summon_magic_level_check(&mut self) {
        self.world.run_summon_magic_level_check();
    }
    fn cut_timed_message_hold(&mut self) {
        if let Some(b) = self.world.battle.message_banner.as_mut()
            && b.hold != 0
        {
            b.hold = 1;
        }
    }
    fn summon_band_exit(&mut self) {
        self.world.casting.module_ctx_278 = 0;
        self.world.casting.module_caption = None;
    }
    fn capture_band_exit(&mut self) {
        self.world.casting.module_ctx_278 = 0;
        // PROT 0966's name line is down by its arm 27; nothing a capture
        // module prints outlives the band.
        self.world.casting.module_caption = None;
    }
    fn camera_yaw_add(&mut self, add: i16) {
        if let Some(cam) = self.world.battle.camera.as_mut() {
            let yaw = cam.action_yaw_in_pass() + i32::from(add);
            cam.store_action_yaw_in_pass(yaw);
        }
    }
    fn camera_frame_height(&mut self, height: i16) {
        self.world.battle.camera_frame_height = height;
        self.world
            .pending_battle_events
            .push(BattleEvent::CameraFrameHeight { height });
    }
    fn camera_variant_pinned(&mut self, style: u8) {
        // The step's write-back stores the same byte; the module tick inside
        // this pass reads it first.
        self.world.battle_ctx.camera_variant = style;
    }
    fn party_setup(&mut self, actor_slot: u8) {
        self.world
            .pending_battle_events
            .push(BattleEvent::PartySetup { actor_slot });
        self.world.build_auto_seed_queue(actor_slot);
    }
    fn monster_setup(&mut self, actor_slot: u8) {
        self.world
            .pending_battle_events
            .push(BattleEvent::MonsterSetup { actor_slot });
        // `FUN_801E7320` (`jal` at `0x801E2CA0`) runs once a turn, and the
        // World has already run it where it arms the monster's turn
        // (`World::maybe_confuse_retarget` on every arming path, over the
        // whole word). Running it again here re-rolled a confused monster's
        // target and drew its `rand()`s twice.
    }
    fn recompute_battle_order(&mut self) {
        self.world
            .pending_battle_events
            .push(BattleEvent::RecomputeBattleOrder);
    }
    /// The capture band's **pager** (`0x6E` arm): retail calls
    /// `FUN_8003EC70(record[+1] + 0x28)`, streaming the cast's own slot-B
    /// module in before `0x70` starts re-entering its tick
    /// (`jal 0x801f2160` at `0x801E50C8`).
    ///
    /// `idx` is the acting actor's `params[0]`, i.e. the queued action id - the
    /// same value retail indexes the spell table with to reach `+1`. So this is
    /// the seam where the module becomes resident. The engine notes the
    /// caster's point here and seats the module's spawn records there on the
    /// band's first `0x70` tick (`spawn_cast_module_fx` resolves the id
    /// through `FUN_801F2160`'s `935 + sub_id` row). The paging *event* still
    /// goes to the host, which owns the capture archive itself.
    ///
    /// REF: FUN_8003EC70 (the pager this seam stands for; the pool holds the
    /// band's records instead of streaming one image)
    fn battle_module_pager(&mut self) {
        self.world.battle_pager_stops_clip();
    }
    fn load_capture_archive(&mut self, idx: u8) {
        self.world
            .pending_battle_events
            .push(BattleEvent::LoadCaptureArchive { idx });
        let slot = self.world.battle_ctx.active_actor as usize;
        let origin = self
            .world
            .actors
            .get(slot)
            .map(|a| {
                [
                    a.move_state.world_x,
                    a.move_state.world_y,
                    a.move_state.world_z,
                ]
            })
            .unwrap_or([0, 0, 0]);
        // A module whose arms' spawns are ported seats them on those arms
        // inside `0x70` (`cast_module_camera::capture_arm_spawns`). The rest
        // go in whole on the band's first `0x70` tick, where the body's first
        // arm runs: the pager only streams the image, so nothing of the
        // module is on screen through `0x6E` / `0x6F`
        // (`che_delilas_megaton_press_mid_cast` holds `0x6F` with none).
        if self.world.capture_per_arm_entry(idx).is_none() {
            self.world.casting.capture_fx_pending = Some(origin);
        }
        // ...and arm the per-frame tick phase `0x70` holds on. Retail's
        // `0x6F` exit zeroes `ctx[+0x279]` (`0x801E5048`) right before it
        // hands over, which is the same reset this does.
        self.world.despawn_summon_actor();
        self.world.arm_capture_cast_module(idx);
    }
    /// The capture band's **per-frame module tick** (`0x70`): retail's
    /// `jal 0x801f2160` at `0x801E50C8`, whose non-zero return holds the
    /// phase. See [`World::capture_stager_tick`].
    fn capture_stager_tick(&mut self) -> bool {
        self.world.module_pass(World::capture_stager_tick)
    }
    fn capture_exit_clears_style(&self) -> bool {
        // The caster's queued action `+0x1DF`: the band has let go of
        // `capture_spell` by the time the exit reads this.
        let action = self
            .world
            .actors
            .get(usize::from(self.world.battle_ctx.active_actor))
            .and_then(|a| a.battle.params.first().copied())
            .unwrap_or(0);
        // PROT 0954 runs ahead of the seam that names the running entry
        // (`World::run_cast_module_code`), so its exit is read off the action.
        let entry = self.world.casting.module_running_entry.or_else(|| {
            self.world
                .cast_module_for(action)
                .filter(|&e| e == legaia_engine_cast::cast_fatal_decision::FATAL_DECISION_ENTRY)
        });
        entry.is_none_or(|e| {
            legaia_engine_cast::cast_module_camera::capture_exit_clears_style(e, action)
        })
    }
    /// The party cast trigger the pre-cast wait runs on its timer's expiry.
    ///
    /// Two arms on the spell id (`sltiu v0,a1,0x25` at `0x801DBFA0`), both
    /// writing the caster's action-parameter stream from `+0x1E0` - which is
    /// `params[1]`, since `params[0]` is `+0x1DF`:
    ///
    /// * `>= 0x25` - every player Seru id: `+0x1E0 = 9` (the summon sub-route
    ///   byte, which *is* `params[1]` in retail - the port also keeps it in
    ///   [`vm::battle_action::BattleActor::sub_route`]), the cast-effect id
    ///   `0x12` at `+0x1E1` and the terminator at `+0x1E2`
    ///   (`0x801DC064..0x801DC09C`). The engine arms its stager here; the
    ///   outcome is the stager's strike.
    /// * `< 0x25` - the per-spell `(anim, effect)` pair list the index at
    ///   `0x801F4E63 + id` picks out of the 8-byte records at `0x801F4EDC`,
    ///   copied pair by pair from `+0x1E0` and closed with `0xFF`
    ///   (`0x801DBFAC..0x801DC060`), read off the disc into
    ///   [`legaia_engine_battle_loop::battle_state::BattleState::spell_anim_pairs`]. With pairs staged the
    ///   band walks them and the cast folds at its exit; an empty list (or no
    ///   disc read) leaves the terminator at `params[1]`, the band goes
    ///   straight to its cleanup, and the owed outcome folds here.
    ///
    /// REF: FUN_801DBF9C (ported as [`World::stage_spell_anim_trigger`])
    fn spell_anim_trigger(&mut self, party_slot: u8, spell_id: u8) {
        self.world.stage_spell_anim_trigger(party_slot, spell_id);
    }
    /// Stage a full-screen fade from the band's template - the summon
    /// band's flash-in (`0x33`) and flash-out (`0x34`) - on the world's one
    /// live fade, which both hosts composite through
    /// [`World::screen_fade_draw`]. Retail's spawn allocates a pool actor
    /// and runs the loader on its `+0x7C` block; the engine's
    /// [`legaia_engine_system::fade::FadeState`] is that block.
    ///
    /// The spawned actor ticks on its spawn pass. The action SM runs inside
    /// the battle frame driver `FUN_80046A20` (`jal 0x801E295C` at
    /// `0x80047048`), which is the actor at the head of list `0x8007C34C`
    /// (spawned from the template at `0x800767DC` by `0x80055FC0`); the fade
    /// spawner links its actor at that list's tail (`FUN_80020454`), and the
    /// walk `FUN_8002519C` reaches it later in the same pass. On `battle_kor_spoon_strike`'s Zenoir film the flash-in's block
    /// on the first `0x34` row already holds delay `17` (`20` less the step-`3`
    /// pass), and six passes later its colour has run three vsyncs of ramp.
    /// The world tick steps its fades ahead of the battle tick, so the
    /// engine's fade stood one pass behind retail's.
    ///
    /// REF: FUN_80024E80 (ported as [`legaia_engine_system::fade::spawn_fade`], which
    /// stamps `id` into the template's last word)
    fn spawn_screen_fade(
        &mut self,
        template: &legaia_engine_battle_vm::battle_action::SummonFadeTemplate,
        id: i16,
    ) {
        let t = legaia_engine_system::fade::FadeTemplate {
            kind: template.kind,
            duration: template.duration,
            start_rgb: template.start_rgb,
            end_rgb: template.end_rgb,
            mode: [template.delay, template.hold, 0],
        };
        // The SM writes the whole template into `0x801C9070` first.
        self.world.casting.fade_block = Some(t);
        self.world.spawn_battle_pass_fade(&t, id);
    }
    fn summon_stager_tick(&mut self) -> bool {
        self.world.module_pass(World::summon_stager_tick)
    }
    fn summon_band_word_in(&mut self, word: i16) {
        self.world.summon_band_word_in(word);
    }
    fn summon_band_word_out(&mut self) -> Option<i16> {
        self.world.summon_band_word_out()
    }
    /// The homing slots the move's effect-script terminator seeded.
    ///
    /// REF: FUN_801E09F8
    fn effect_child_slots(&self) -> ([u8; 4], [u8; 4]) {
        self.world.homing_child_slots()
    }
    /// `FUN_801DC0A0(actor, case)`: the cast-effect driver's camera script.
    /// The case's shot goes to the battle camera when the magic band's
    /// `0x2A..=0x2D` arms made the call (they arm no `FUN_801D5854` case),
    /// and its hand-off is written back over the queue byte under the cursor
    /// (`s3 = actor + 0x1DF + ctx[+0x15]`), which the next pass reads.
    ///
    /// Case `0x13`'s render stores land on the caster: `+0x21C = 4`, `+0x21F = 2`
    /// (`0x801DCE54..0x801DCE60`), which is what turns Astral Wave's caster blue.
    ///
    /// Case `1`'s `ctx[+0x24C] = 0xFD` is the kernel's: a host cannot write the
    /// context the step writes back.
    ///
    /// REF: FUN_801DC0A0
    fn spell_anim_sustain(&mut self, actor_id: u8, anim_id: u8) {
        self.world
            .pending_battle_events
            .push(BattleEvent::SpellAnimSustain { actor_id, anim_id });
        let inputs = crate::battle_cam_inputs::spell_cam_inputs(self.world, actor_id, anim_id);
        let step = legaia_engine_battle_vm::battle_cam_script::spell_cam_case(&inputs);
        if let Some(a) = self.world.actors.get_mut(usize::from(actor_id)) {
            if let Some(next) = step.next_case {
                let i = usize::from(a.battle.strike_index);
                if let Some(b) = a.battle.params.get_mut(i) {
                    *b = next;
                }
            }
            if step.clear_hit_bound {
                a.battle.hit_count_bound = 0;
            }
            if let Some((flag, selector)) = step.render {
                a.battle.render_flag = flag;
                a.battle.impact_state = selector;
            }
        }
        if legaia_engine_battle_vm::battle_cam_script::SPELL_CAM_STATES
            .contains(&self.world.battle_ctx.action_state)
        {
            self.world.battle.spell_cam = Some(inputs);
        }
    }
    fn apply_damage(&mut self, icon: u8, page: u8, target_slot: u8, party_slot: u8) {
        self.world.fold_battle_item_action(icon, page, target_slot);
        self.world
            .pending_battle_events
            .push(BattleEvent::ApplyDamage {
                icon,
                page,
                target_slot,
                party_slot,
            });
    }
    /// Retail's present-party list `DAT_8007BD10[slot]`, which the engine
    /// mirrors as [`World::party_roster_slot`] - 1-based, so `id - 1` is the
    /// roster index the character record sits at. Monster slots report `4`,
    /// the value the cast-cue dispatcher's enemy leg tests for.
    /// The Point Card goes back in the bag as the action starts
    /// (`jal 0x800421d4` with `(0xFE, 1)` at `0x801F3A58`), and the character
    /// speaks over it: `FUN_8003D53C(char + 0x19, 0, 0x5A)` at
    /// `0x801F3A6C..0x801F3A80`.
    ///
    /// PORT: FUN_801F3990 (the `+0x1DF == 0xFE` leg)
    fn cast_item_give(&mut self, voice_arg: u8) {
        let _ = self.world.party.inventory.add(0xFE, 1);
        self.world
            .push_battle_xa_cue(legaia_engine_system::sound_state::XaVoiceClip {
                clip: u32::from(voice_arg),
                channel: 0,
                duration_sectors: 0x5A,
            });
    }
    fn roster_character_id(&self, slot: u8) -> u8 {
        if slot < self.world.party.party_count {
            self.world.party_roster_slot(slot as usize) as u8 + 1
        } else {
            4
        }
    }
    /// `(class, tier)` of the item's descriptor in the disc item-effect table
    /// (`0x800752C0`, resolved through the item property record's `+1`
    /// subtype) - `World::tables.item_effects`, the same table the field/battle item
    /// menus gate usability on. `None` without a disc image.
    ///
    fn item_effect_class_pair(&self, item_id: u8) -> Option<(u8, u8)> {
        let eff = self.world.tables.item_effects.as_ref()?.effect(item_id)?;
        Some((eff.class, eff.tier))
    }
    /// The spell-side sibling: `+1` of the same 12-byte spell record
    /// `spell_class_byte` reads `+0` from, so a cast's class *and* tier both
    /// come from the disc. Together they are what the commit stamps into
    /// `actor[+0x1E8]` / `[+0x1E9]`, and what decides a healing/buff spell's
    /// cue group and `battle_cast_cue`'s class-`7` sub-class gate.
    fn spell_sub_class_byte(&self, spell_id: u8) -> Option<u8> {
        self.world.spell_table_sub_class(spell_id)
    }
    /// The two cue-group tables off PROT 0898, through the installed
    /// move-power catalog's [`EffectAuxTables`](legaia_game_tables::move_power::EffectAuxTables) -
    /// the same holder `World::spawn_action_table_effect` reads the effect
    /// prototypes from, so the group ids, the SFX map and the prototypes all
    /// come from one parse of one overlay.
    fn cue_tables(&self) -> Option<(&[u8], &[u8])> {
        let aux = self.world.tables.move_power.as_ref()?.aux_tables()?;
        Some((aux.cue_group_bytes(), aux.clut_map()))
    }
    /// Place one expanded cue.
    ///
    /// The two arms go to the two spawn paths retail's own arms go to, on the
    /// **world** rather than through a host-drained queue, so both the native
    /// window and the browser play page get them without either having to
    /// know the cue group exists: `Actor` (`id & 0x80` set) is the 2D effect
    /// pool (`FUN_801DFDF0` -> [`World::try_spawn_effect`]) and `Effect` is
    /// the `0x801F6324` prototype scene (`FUN_80050ED4` ->
    /// [`World::spawn_action_table_effect`]).
    ///
    /// The third table's non-zero byte is **not** a sound cue and is dropped
    /// here: `0x801F6418` is a CLUT source x and `FUN_80058490` is
    /// `MoveImage`, so retail's arm is a palette-row blit, not a sound
    /// submit. See the `CueSpawn::Effect` arm below and
    /// [`legaia_engine_battle::battle_effect_clut`].
    ///
    /// The spawn position is the cue actor's own live position, which is what
    /// retail builds the transform from (`actor[+0x34]`/`+0x38` for the
    /// translation, `+0x44..+0x4A` for the rotation).
    fn spawn_cue(
        &mut self,
        actor_slot: u8,
        spawn: legaia_engine_battle_vm::battle_cue_group::CueSpawn,
    ) {
        use legaia_engine_battle_vm::battle_cue_group::{CUE_TINT_BLEND, CUE_YAW_BIAS, CueSpawn};
        let at = self
            .world
            .actors
            .get(actor_slot as usize)
            .map(|a| {
                [
                    a.move_state.world_x,
                    a.move_state.world_y,
                    a.move_state.world_z,
                ]
            })
            .unwrap_or([0; 3]);
        match spawn {
            CueSpawn::Actor { id, yaw } => {
                self.world.try_spawn_effect(id, at, (yaw as u16) & 0xFFF);
            }
            // `clut_x` is a VRAM x coordinate, not a cue id: the arm is
            // `MoveImage({x = clut_x, y = 476, w = 16, h = 1}, 224, 476)`
            // (`0x801E2400..0x801E2450`), the palette the effect's mesh draws
            // through, swapped in ahead of its spawn. A heal's pillar is gold
            // on it and the row's earlier occupant's green without it.
            CueSpawn::Effect {
                effect_index,
                clut_x,
                tint,
                ..
            } => {
                if let Some(x) = clut_x {
                    self.world.battle.vram_moves.push(
                        legaia_engine_field::script_vram_move::ScriptVramMove {
                            src: (i16::from(x), 476),
                            size: (16, 1),
                            dst: (224, 476),
                        },
                    );
                }
                // The spawn's pose is the cue actor's rotation blob
                // `+0x44..+0x4A` with `+0x46 += 0x800` (`0x801E2338..
                // 0x801E236C`), passed as `FUN_80050ED4`'s second argument
                // (`addiu a1,sp,0x18` at `0x801E245C`), at scale `0x1000`.
                // A battle body's `+0x44` / `+0x48` stand at `0`, so the trio
                // is the walk's own `(0, facing + 0x800, 0)`. A heal's
                // pillar pair turns `+-1872` about Y from there: spawned at
                // yaw `0`, its rays stood a quarter turn and more off
                // retail's.
                let yaw = self
                    .world
                    .actors
                    .get(actor_slot as usize)
                    .map(|a| a.battle.facing_angle as i16)
                    .unwrap_or(0);
                let rot = [0, yaw.wrapping_add(CUE_YAW_BIAS as i16), 0];
                if self.world.spawn_action_table_effect_posed(
                    effect_index,
                    at,
                    rot,
                    legaia_engine_effects::summon::SPAWN_RENDER_SCALE,
                ) && let Some(word) = tint
                    && let Some(root) = self
                        .world
                        .casting
                        .active_action_fx
                        .last_mut()
                        .and_then(|scene| scene.parts.first_mut())
                {
                    // `sh v0,0x78(a0)` / `sw v0,0x74(a0)` on the spawn's
                    // returned node (`0x801E2484..0x801E2494`). The seater
                    // has run the part's program once by then (`jal
                    // 0x80023070` at `0x80021DC0`), so these stores win over
                    // its own op `0x0C`: an elixir's crystals fade to the
                    // body's red from level `0x800`, not to black from
                    // `0x1000`.
                    root.seat_pokes.extend([
                        (0x78, CUE_TINT_BLEND),
                        (0x74, word as u16),
                        (0x76, (word >> 16) as u16),
                    ]);
                }
            }
        }
    }
    /// The cast-start one-shot (`FUN_8004FCC8`), run through the
    /// dispatcher's own split.
    ///
    /// Every id the cast-cue band produces on the party leg is
    /// `roster_id * 0x10 + 0xF8..0xFC` with a 1-based roster id, so `>= 0x108`:
    /// a **CD-XA** clip, not an SPU descriptor (`sltiu v0,s0,0x100` at the
    /// dispatcher's head). It is the character's voice on an ordinary item
    /// use - `0x0108` for Vahn's Healing Leaf - and was measured starting a
    /// clip through `FUN_8003D53C` on every driven item action
    /// (`docs/subsystems/battle-action.md`, "The one caller is state `0x3D`").
    /// So the id goes through [`vm::battle_cast_cue::admit_voice_cue`] (the
    /// busy-drive gate, the slot remap, the span table) onto
    /// [`crate::world::AudioState::battle_xa_cues`], the `(clip, channel,
    /// dur)` channel both hosts play through their XA lane. Pushing the raw id
    /// onto the SFX queue instead had both hosts classify it as a voice and
    /// decline it, so an item turn was silent apart from whatever clip it
    /// staged.
    ///
    /// An id below `0x100` goes on the SFX ring the dispatcher's way - `id - 1`
    /// under `0x40` ([`World::dispatch_battle_cue`]).
    fn one_shot_sfx(&mut self, cue_id: u16) {
        self.world.dispatch_battle_cue(cue_id);
    }
    /// The acting character's learned-spell record, for the queued-magic
    /// follow-up guard. Party slots only - retail reaches the record through
    /// `DAT_8007BD10[slot] - 1` and a monster slot has none.
    fn caster_spell_list(&self, party_slot: u8) -> Option<(Vec<u8>, Vec<u8>)> {
        if party_slot >= self.world.party.party_count {
            return None;
        }
        let rslot = self.world.party_roster_slot(party_slot as usize);
        let list = self.world.party.roster.members.get(rslot)?.spell_list();
        Some((list.ids.to_vec(), list.levels.to_vec()))
    }
    /// Character record `+0xF8` - word 1 of the 4-word accessory-passive
    /// bitfield [`World::refresh_party_ability_bits`] rebuilds from equipment.
    /// Distinct from `character_ability_bits`, which is word 0 (`+0xF4`).
    fn character_ability_bits_high(&self, party_slot: u8) -> u32 {
        if party_slot >= self.world.party.party_count {
            return 0;
        }
        let rslot = self.world.party_roster_slot(party_slot as usize);
        let Some(member) = self.world.party.roster.members.get(rslot) else {
            return 0;
        };
        let bits = member.ability_bits();
        u32::from_le_bytes([bits[4], bits[5], bits[6], bits[7]])
    }

    fn spirit_turn_ap(&self) -> i16 {
        self.world.run_spirit_ap()
    }
    /// Character record `+0x185` count / `+0x186..` ids - the displayed-skill
    /// list the AI auto-fill arm draws its queue bytes from.
    fn learned_arts(&self, party_slot: u8) -> Vec<u8> {
        if party_slot >= self.world.party.party_count {
            return Vec::new();
        }
        let rslot = self.world.party_roster_slot(party_slot as usize);
        let Some(member) = self.world.party.roster.members.get(rslot) else {
            return Vec::new();
        };
        let skills = member.displayed_skills();
        let n = (skills.count as usize).min(skills.ids.len());
        skills.ids[..n].to_vec()
    }
    /// The disc-parsed [`legaia_art::ArtRecord`] for `(character, action)` -
    /// `World::tables.art_records`, the same map the entry resolver reads its
    /// per-strike power profile out of.
    ///
    /// The record supplies an art hit's side data - the status effect and
    /// the per-hit cue (`legaia_engine_battle_vm::battle_action::art_strike_info_for_hit`,
    /// `World::apply_art_hit_side_data`); the power byte itself is the clip
    /// entry's, so an art whose record is not loaded still resolves its
    /// damage. The trait default answers `None` for every pair.
    fn art_record(
        &self,
        character: legaia_art::Character,
        action: legaia_art::ActionConstant,
    ) -> Option<&legaia_art::ArtRecord> {
        self.world.tables.art_records.get(&(character, action))
    }
    fn apply_art_strike(&mut self, info: legaia_engine_battle_vm::battle_action::ArtStrikeInfo) {
        // Resolve per-slot weapon attack and the defense the art targets.
        // Base ATK plus the art arm of the execution-time equipment fold:
        // command `0x11` adds half the sum of all five equipment slots'
        // attack bytes (`FUN_801EC3E4`, `PTR_801CF4B4[5]`).
        let mut attack = self
            .world
            .battle
            .attack
            .get(info.actor_slot as usize)
            .copied()
            .unwrap_or(0);
        if let Some(bonuses) = self.world.battle.equip_atk.get(info.actor_slot as usize)
            && let Some(fold) = legaia_engine_battle_vm::battle_formulas::arms_weapon_atk_fold(
                legaia_engine_battle_vm::battle_formulas::ARMS_ART_COMMAND,
                bonuses,
            )
        {
            attack = attack.saturating_add(fold);
        }
        let defense = self
            .world
            .battle
            .resolve_battle_defense(info.target_slot, &info);
        let outcome = legaia_engine_battle::art_strike::apply_art_strike(attack, defense, &info);
        // Seed the target's HP-bar ramp the way every other damage entry
        // point does (`World::apply_battle_hp_delta`). The HP itself is
        // applied downstream by `fold_battle_event`, so only the *bar* side
        // is armed here - without it an art landed through the state machine
        // moves live HP with no ramp, which is the one visible difference
        // between this seam and the melee one. A petrified target absorbs the
        // hit and owes the bar nothing, matching the fold's own guard.
        if let Some(dmg) = outcome.damage
            && dmg > 0
            && !self.world.battle.actor_is_petrified(info.target_slot)
        {
            let petrified_free = i32::from(dmg);
            if let Some(t) = self.world.actors.get_mut(info.target_slot as usize) {
                t.battle.arm_hp_bar();
                t.battle.accumulate_hp_bar(petrified_free);
            }
        }
        self.world
            .pending_battle_events
            .push(BattleEvent::ApplyArtStrike {
                actor_slot: info.actor_slot,
                target_slot: info.target_slot,
                strike_index: info.strike_index,
                outcome,
            });
        // Retail runs its learn-on-use check (`FUN_801EFBFC`) per accepted art
        // inside the queue-builder; the engine reaches the same decision from
        // the strike that art produced, which is the first point on the port's
        // path where both the acting party slot and the art id are resolved.
        // Only a party slot has a character record with a learned-art list.
        if self.world.battle_seat_map().is_party(info.actor_slot) {
            let art_id = info.art.as_byte();
            // Keyed by ROSTER slot, the same index `World::save_full` writes
            // `learned_arts_mask` under - not the battle ordinal.
            let roster = self.world.party_roster_slot(info.actor_slot as usize) as u8;
            self.world.notify_art_used(roster, art_id);
        }
    }
    fn duck_audio_level(&mut self, target_pct: u8) {
        // The Done band's arm adds twice the step (`0x801E5FA4`), the
        // others take it off once.
        let up = target_pct == 100;
        let step = self.world.battle_sm_frame_dt().clamp(0, 127) as u8;
        self.world
            .ramp_audio_level(target_pct, step << u8::from(up), up);
    }

    fn rest_audio_level(&mut self) {
        self.world.audio.live_level.rest();
        self.world
            .pending_battle_events
            .push(BattleEvent::RestAudioLevel);
    }
}

impl World {
    /// The party cast trigger's writes for `spell_id` on `party_slot`: the
    /// body of [`BattleActionHost::spell_anim_trigger`], which documents the
    /// two arms.
    ///
    /// PORT: FUN_801DBF9C
    pub fn stage_spell_anim_trigger(&mut self, party_slot: u8, spell_id: u8) {
        use legaia_engine_battle_vm::battle_action::{
            SPELL_TRIGGER_SUMMON_MIN_ID, SUMMON_CAST_EFFECT_ID,
        };
        self.pending_battle_events
            .push(BattleEvent::SpellAnimTrigger {
                party_slot,
                spell_id,
            });
        if spell_id >= SPELL_TRIGGER_SUMMON_MIN_ID {
            if let Some(a) = self.actors.get_mut(party_slot as usize) {
                a.battle.sub_route = 9;
                a.battle.params[1] = 9;
                a.battle.params[2] = SUMMON_CAST_EFFECT_ID;
                a.battle.params[3] = 0xFF;
            }
            // A creature still on the seat belongs to no cast by now. Left
            // there, it would take the clip this cast's module stages on its
            // own creature, whose installer then clears the byte: the module
            // waits for the end of a clip that never plays.
            self.despawn_summon_actor();
            self.arm_summon_stager(party_slot, spell_id);
        } else {
            let pairs: Vec<(u8, u8)> = self
                .battle
                .spell_anim_pairs
                .pairs(spell_id)
                .map(<[(u8, u8)]>::to_vec)
                .unwrap_or_default();
            if let Some(a) = self.actors.get_mut(party_slot as usize) {
                let n = a.battle.params.len();
                let mut end = 1usize;
                for (k, (anim, effect)) in pairs.iter().enumerate() {
                    let at = 1 + 2 * k;
                    if at + 2 >= n {
                        break;
                    }
                    a.battle.params[at] = *anim;
                    a.battle.params[at + 1] = *effect;
                    end = at + 2;
                }
                a.battle.params[end] = 0xFF;
            }
            if pairs.is_empty() {
                self.fold_pending_cast();
            }
        }
    }
}

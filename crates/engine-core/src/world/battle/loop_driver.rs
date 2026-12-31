//! The per-frame live battle loop, basic-attack strike, target resolution, and
//! status-block / defeat predicates (incl. the Final Heal revive sweep). Split
//! out of `battle.rs` as additional `impl World` blocks; no logic change from
//! the original inline definitions.

use super::*;
use legaia_engine_mode::mode::SceneMode;

/// The `+0x16E` status word's Stone bit.
const STONE_WORD_BIT: u16 = 0x0004;
mod hits;
#[cfg(feature = "test-drivers")]
pub use hits::MeleeApply;
mod round;

impl World {
    /// Apply a signed HP change to a battle slot **through the retail HP-bar
    /// machinery**: live HP moves at once, the displayed bar is left owing the
    /// difference, and the per-frame ramp
    /// ([`vm::battle_action::tick_hp_bars`], retail `FUN_80047430`) walks it
    /// down a quarter at a time.
    ///
    /// `delta` is positive for damage. The clamp against max HP on the heal
    /// side and the `hp == 0 -> liveness = 0` edge are the engine's existing
    /// per-site behaviour, folded here so every damage entry point seeds the
    /// accumulator the same way. Returns the amount live HP actually moved by
    /// (positive = HP lost), which is also what gets seeded - a hit that
    /// saturates at zero owes the bar only the distance it really travelled.
    ///
    /// The bar is *armed* on the first change ([`BattleActor::arm_hp_bar`]).
    /// Retail seeds `+0x172` at battle load instead; arming here is equivalent
    /// because there is no desync to inherit before the first write, and it
    /// keeps a host that never damages anyone in the "bars not animated" state
    /// the port started from.
    ///
    /// REF: FUN_801EC3E4 (the accumulating seed this uses)
    pub(in crate::world) fn apply_battle_hp_delta(&mut self, slot: usize, delta: i32) -> i32 {
        let Some(a) = self.actors.get(slot) else {
            return 0;
        };
        let before = a.battle.hp;
        let mut hp = if delta >= 0 {
            before.saturating_sub(delta.min(i32::from(u16::MAX)) as u16)
        } else {
            before
                .saturating_add((-delta).min(i32::from(u16::MAX)) as u16)
                .min(a.battle.max_hp)
        };
        // An expansion boss script's last stand holds the first lethal blow
        // at 1 HP (never without a pack).
        if hp == 0 && before > 0 && a.battle.max_hp > 0 && self.expansion_survives_lethal(slot) {
            hp = 1;
        }
        let a = &mut self.actors[slot];
        a.battle.arm_hp_bar();
        a.battle.hp = hp;
        let moved = i32::from(before) - i32::from(a.battle.hp);
        a.battle.accumulate_hp_bar(moved);
        // `hp == 0 -> liveness = 0` holds for **present** actors only - the
        // same `max_hp > 0` guard the per-tick dead-marking sweep in
        // [`Self::step_battle_frame`] applies. A seated-but-unrolled slot
        // (`max_hp == 0`, the hollow party shape the seated-vs-dead fix
        // documents) taking a zero-damage hit is not a death; retail cannot
        // even represent the state (battle load always stats a seated slot),
        // so the two port sites must at least agree with each other.
        if a.battle.max_hp > 0 && a.battle.hp == 0 {
            a.battle.liveness = 0;
        }
        moved
    }

    /// One frame of HP-bar ramp across every battle slot.
    ///
    /// The retail split is by pool slot, not by side: slots `0..=2` drain a
    /// quarter of the outstanding delta per frame, everything else settles in
    /// one frame (`FUN_80047430`'s `sltiu v0,s1,0x3` at `0x800474F4`). Retail
    /// seats monster `k` at pool slot `3 + k` whatever the party size; the
    /// engine compacts it to `party_count + k`, so the slot goes through
    /// [`World::battle_seat_map`] - read raw, a small party's first monster
    /// ramped on the party arm.
    ///
    /// REF: FUN_80047430 (kernel + `// PORT:` tags in
    /// `legaia_engine_battle_vm::battle_hp_bar`)
    ///
    /// With [`crate::world::WorldToggles::hp_readout_guard`] on, a party
    /// slot left in the absorbing state - displayed HP off its resting value
    /// with a zero accumulator, which retail's drain never moves - first gets
    /// the difference re-seeded into the accumulator. The ramp then counts
    /// the readout to rest and state `0x51`'s settle check opens. Off (retail
    /// mode), the ramp runs exactly as retail's.
    ///
    /// The resting value is live HP **less the combo total still banked**
    /// ([`readout_rest`]): a melee combo seeds the readout hit by hit while
    /// live HP waits for the one end-of-combo write, so mid-combo the readout
    /// legitimately sits below live HP with its accumulator drained. Measured
    /// against live HP alone, the guard would count that readout back up
    /// between hits - a down / up / down roll on every multi-hit attack.
    ///
    /// The guard also caps the accumulator at the figure on the bar. Retail's
    /// melee seed makes that cap (`0x801EDB70`), its cast appliers do not:
    /// they clamp the damage against **live** HP (`0x801F77D8..0x801F7814` in
    /// PROT 0965, Doomsday) and add the whole of it. A readout already below
    /// live HP, on a combo still banked, then drains through zero and the
    /// halfword reads `65529`. No monster reaches that with its own casts
    /// (`no_monster_cast_wraps_a_party_readout`); a fight that hands a cast to
    /// another caster does, on a clip of its that carries a hit.
    pub(in crate::world) fn tick_battle_hp_bars(&mut self) {
        let seats = self.battle_seat_map();
        let guard = self.toggles.hp_readout_guard;
        for (slot, a) in self.actors.iter_mut().enumerate() {
            let slot = u8::try_from(slot).unwrap_or(u8::MAX);
            let retail_slot = seats.retail(slot);
            if guard
                && retail_slot.is_party()
                && let Some(shown) = a.battle.hp_display
            {
                let rest = readout_rest(a.battle.hp, a.battle.damage_accum);
                if a.battle.hp_bar_pending == 0 && shown != rest {
                    a.battle.hp_bar_pending = i32::from(shown) - i32::from(rest);
                }
                a.battle.hp_bar_pending = a.battle.hp_bar_pending.min(i32::from(shown));
            }
            a.battle.tick_hp_bar(retail_slot);
            a.battle.tick_mp_bar(retail_slot);
        }
    }

    /// Rebuild the four cast-census bytes on the battle context - the head of
    /// retail's per-frame cast tick.
    ///
    /// Before this ran, `ctx[+0x249]` / `ctx[+0x24D]` / `ctx[+0x24A]` /
    /// `ctx[+0x24B]` were modelled on [`vm::battle_action::BattleActionCtx`]
    /// and read by the magic band, but nothing outside tests ever wrote them -
    /// the same inert-gate shape the HP-bar settle check had.
    ///
    /// REF: FUN_801E09F8 (census head; kernel + `// PORT:` tag in
    /// `legaia_engine_battle_vm::battle_cast_census`)
    pub(in crate::world) fn tick_battle_cast_census(&mut self) {
        // A copy, written back, as `step_battle` does: host queries read
        // `world.battle_ctx`, and the census takes the host shared, so
        // nothing writes the world's copy in between.
        let mut ctx = self.battle_ctx.clone();
        let host = BattleHostImpl { world: self };
        legaia_engine_battle_vm::battle_action::tick_cast_census(&host, &mut ctx);
        self.battle_ctx = ctx;
    }

    /// The action SM's anim-rate restore on its own, as its tail runs it
    /// (`legaia_engine_battle_vm::battle_action::restore_action_anim_rates`).
    ///
    /// Public as the seam the retail-kernel differential drives.
    ///
    /// REF: FUN_801E93C8
    pub fn restore_battle_anim_rates(&mut self) {
        let mut ctx = self.battle_ctx.clone();
        let mut host = BattleHostImpl { world: self };
        legaia_engine_battle_vm::battle_action::restore_action_anim_rates(&mut host, &mut ctx);
        self.battle_ctx = ctx;
    }

    /// The action SM's `0x51` HP-bar settle check on its own
    /// (`legaia_engine_battle_vm::battle_action::hp_bar_drain_pending`).
    ///
    /// Public as the seam the retail-kernel differential drives.
    ///
    /// REF: FUN_801E7250
    pub fn battle_hp_bar_drain_pending(&mut self) -> bool {
        let ctx = self.battle_ctx.clone();
        let host = BattleHostImpl { world: self };
        legaia_engine_battle_vm::battle_action::hp_bar_drain_pending(&host, &ctx)
    }

    /// The capture takedown the action SM's state `0x68` runs on a captured
    /// monster's seat, on its own
    /// (`legaia_engine_battle_vm::battle_action::capture_takedown`).
    ///
    /// Public as the seam the retail-kernel differential drives.
    ///
    /// REF: FUN_801E7824
    pub fn battle_capture_takedown(&mut self, slot: u8) {
        let mut host = BattleHostImpl { world: self };
        legaia_engine_battle_vm::battle_action::capture_takedown(&mut host, slot);
    }

    /// Per-frame battle-side driver for the live gameplay loop. Gated by
    /// [`crate::world::WorldToggles::live_gameplay_loop`] in [`Self::tick`].
    ///
    /// Wraps [`Self::step_battle`] with the host-side glue retail performs
    /// through the render + animation systems, so the battle resolves from
    /// `tick` alone:
    ///
    /// - **Damage application.** Drains this step's [`BattleEvent`]s and
    ///   folds [`BattleEvent::ApplyArtStrike`] damage into target HP. A
    ///   generic physical attack (no art) is applied on the
    ///   `AttackChain -> AttackRecovery` edge via [`Self::apply_basic_attack`].
    /// - **Liveness.** Any combatant whose HP hit zero is marked dead so the
    ///   SM's wipe scan sees it.
    /// - **Turn cycling.** When the SM idles at `EndOfAction` with monsters
    ///   still alive, the next party member is re-armed (v0.1 keeps monsters
    ///   passive - party turns only).
    /// - **Recovery edge.** Clears `ADVANCE_DONE` at `AttackRecovery`, the
    ///   edge the retail recovery animation drives.
    ///
    /// On [`StepOutcome::BattleComplete`] it runs [`Self::finish_battle`] to
    /// apply loot and return to the field.
    /// The Lost Grail "Final Heal" auto-revive sweep.
    ///
    /// PORT: FUN_801e6968 (battle overlay 0898;
    /// `ghidra/scripts/funcs/overlay_battle_action_801e6968.txt`) - the
    /// action-cleanup helper state `0x50` of `FUN_801E295C` calls before its
    /// liveness count. For each party member in scope that is **down** (live
    /// HP `+0x14C` == 0) and carries ability bit `0x27` - *Final Heal*, the
    /// Lost Grail passive, record `+0xF8 & 0x80` (bit 39 = word 1 bit 7 of
    /// the `+0xF4` bitfield) - retail:
    ///
    /// - revives at **full max HP** via `FUN_800402F4(4, 1, slot)` (the
    ///   item-effect apply handler's revive class with the non-zero tier:
    ///   `uVar13 = max_hp`, statuses cleared - `800402f4.txt` case 4);
    /// - **consumes one equipped Lost Grail** (item id `0xE7`): zeroes the
    ///   first accessory slot (record `+0x19B..+0x19D`, equipment array
    ///   indices 5..8) holding `0xE7` and clears the ability bit;
    /// - re-sets the bit when another Lost Grail is still equipped (the
    ///   second slot scan).
    ///
    /// Retail dispatches on the acting actor's target byte (`+0x1DD` `< 3`
    /// = the single party target, `== 8` = sweep all party slots;
    /// [`legaia_engine_battle::final_heal::final_heal_sweep`], which the
    /// retail-exec differential runs against the routine). The engine sweeps
    /// the whole party after each step instead. That matches for a member
    /// downed by an action aimed at it or at the whole party, which revives
    /// in the same action; a member downed some other way revives here at
    /// once, where retail waits for the cleanup of the next action that
    /// targets it. The per-member arm - bit, Lost Grail spend, bit kept while
    /// another is equipped or when none was - is the kernel's
    /// ([`legaia_engine_battle::final_heal::final_heal_member`]). Item id `0xE7` = "Lost Grail"
    /// (disc-decoded `SCUS_942.54` item table); passive `0x27` mapping per
    /// `docs/formats/accessory-passive-table.md`. The dump's tail (first
    /// monster slot dead + `DAT_8007BD0C == 0xB5` boss-transition arm,
    /// `0x801E6CE4..0x801E6D64`) is the second battle stage-id writer - the
    /// Cort form transition to stage 3 / entry 969 - ported separately as
    /// [`legaia_engine_battle::battle_stage_module::boss_transition_stage_id`], run at the
    /// head of cleanup state `0x50` by [`World::run_boss_transition_arm`].
    ///
    /// REF: FUN_800402F4 (the revive arm this calls - case 4, tier 1 = full
    /// max HP + status clear)
    pub(in crate::world) fn apply_final_heal_revives(&mut self) {
        use legaia_engine_battle::final_heal::{FinalHealMember, final_heal_member};
        let pc = (self.party.party_count.min(3) as usize).min(self.actors.len());
        for slot in 0..pc {
            let (max_hp, down) = {
                let a = &self.actors[slot].battle;
                (a.max_hp, a.max_hp > 0 && a.hp == 0)
            };
            if !down {
                continue;
            }
            // The Lost Grail + ability bit live on the occupying character's
            // record; the revive itself targets the battle ordinal's mirrors.
            let char_slot = self.party_roster_slot(slot);
            let Some(record) = self.party.roster.members.get_mut(char_slot) else {
                continue;
            };
            let mut bits = record.ability_bits();
            let mut m = FinalHealMember {
                hp: 0,
                ability_word1: u32::from_le_bytes([bits[4], bits[5], bits[6], bits[7]]),
                accessories: record.accessories(),
            };
            // The bit spends the first equipped Lost Grail (accessory slots
            // 5..8) and stays while another is equipped.
            if !final_heal_member(&mut m) {
                continue;
            }
            for (i, &id) in m.accessories.iter().enumerate() {
                record.set_worn_slot(legaia_save::ACCESSORY_SLOT_0 + i, id);
            }
            bits[4..8].copy_from_slice(&m.ability_word1.to_le_bytes());
            record.set_ability_bits(bits);
            // Full revive (FUN_800402F4 class 4, tier 1): max HP + statuses
            // cleared; liveness restored so the SM's scans see them alive.
            self.battle.status_effects.cure_all(slot as u8);
            let a = &mut self.actors[slot].battle;
            // Retail sweeps in cleanup state `0x50`, after the killing
            // action has played out and its hit's ramp has carried the
            // readout down to the live zero. The port's post-damage sweep
            // runs on the hit's own tick, with that ramp still in flight, and
            // the revive's seed is an assignment that discards it - which
            // left the readout above max HP by the undrained remainder, a
            // `hp != hp_display` pair with a zero accumulator that parks the
            // `0x51` gate for good (soak: `jouina`, a member downed and
            // Final-Healed by one enemy hit). Settle the readout first, as
            // the elapsed ramp would have.
            // REF: FUN_801E6968, FUN_80047430
            a.resync_hp_bar();
            let before = a.hp;
            a.hp = max_hp;
            a.liveness = 1;
            // ...including that routine's readout seed. A revive that writes
            // live HP alone leaves `hp != hp_display` with a zero accumulator,
            // and the ramp's `+0x10 != 0` guard makes that pair absorbing - the
            // `0x51` gate would then park the fight on the member Final Heal
            // just saved.
            let delta = i32::from(a.hp) - i32::from(before);
            if delta != 0 {
                a.assign_hp_bar(delta.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16);
            }
            // Retail throws no numeral: `FUN_801E6968` and the applier's
            // revive arm push nothing onto the ring, so the readout rolls up
            // to max HP alone. The heal-numeral enhancement throws one.
            self.raise_revival_fade(slot);
            self.push_heal_numeral(slot as u8, max_hp);
        }
    }

    pub(in crate::world) fn live_battle_tick(&mut self) -> Option<StepOutcome> {
        use legaia_engine_battle_vm::battle_action::{ActionState, ActorFlags};

        // A party wipe with the scripted-loss latch clear has left battle:
        // MAIN INIT's back-from-battle arm stores `game_mode = 0x16` (CARD
        // INIT, `FUN_8003AEB0` `0x8003B5D4..0x8003B5EC`), so no battle frame
        // runs again. The port keeps the battle scene up only as the frozen
        // frame the game-over hand-off draws over; ticking its state
        // machines would start a fresh round on the members the wipe floor
        // stood back up (`0x8004FB94..0x8004FBA4`).
        // REF: FUN_8003AEB0
        if self.game_over_hold {
            return None;
        }

        // The modelled CD drive: one clip read span elapses per frame.
        self.audio.battle_xa_busy_frames = self.audio.battle_xa_busy_frames.saturating_sub(1);
        self.audio.battle_xa_load_frames = self.audio.battle_xa_load_frames.saturating_sub(1);

        // The battle template's tick runs in the actor pool on every battle
        // frame, whoever owns the rest of it, and ends in the passive sweep.
        // Its head is the seek-ahead selector, the sweep its tail call
        // (`jal 0x8004CE2C` at `0x8004DC4C`).
        // REF: FUN_8004DA00
        let _ = self.tick_voice_seek_selector();
        self.tick_battle_passive_sweep();

        // The side-band pass: the frame driver runs it first on every battle
        // frame (`FUN_80046A20`, `jal 0x80056208` at `0x80046D60`), ahead of
        // the results sequencer and both state machines. While a boss-stage
        // module owns the fight nothing else runs.
        // REF: FUN_80046A20
        if self.tick_battle_sideband() {
            // A film's module frames take the recording's steps, as its
            // action passes do. Without a track they keep the last action's
            // step: the engine has no price for a module's frame.
            let film = self.battle.retail_step_track.as_ref();
            if film.is_some_and(|t| t.armed()) && self.battle.pass_step() != 0 {
                self.stage_pass_frame_cost();
            }
            return None;
        }

        // `ctx.menu_open` is retail's side-band applier stage `ctx[+0x276]`:
        // the turn pick (`FUN_801DABA4`) and the summon-invoke arm seed it to
        // `1`, and `FUN_801F12D0` steps it back to `0` once the slots it
        // streams have landed, whichever band the battle is in - the round
        // start's seed runs through the command band. The engine's side-band
        // is resident, so the stage stands for the reads' CD time only: up
        // for `sideband_token_vsyncs` of its base, then down. Module arms
        // that poll it, the `0x0B` hold, the `0x35` band-word clamp and the
        // Done band's `0x51` gate wait that long, as retail's do.
        self.tick_sideband_token();

        // The battle has ended and its presentation owns the frame: retail's
        // battle tick runs the results sequencer instead of the action SM
        // while `DAT_8007BD71 == 0xFE` (`FUN_80046A20` `0x80047040` /
        // `0x800470D0`), and nothing else - no round prompt, no turn cycling,
        // no menu - until the exit gate fires. The engine's loader is
        // synchronous, so the byte reads `0xFE` with a sequence up and `0xFF`
        // otherwise, and the opening counter has run out by the time a
        // battle frame dispatches. The SM pass that ends the fight is the
        // sequence's first pass (`begin_battle_end_sequence`), as retail's
        // re-read at `0x800470D0` hands that frame to the sequencer
        // (`FrameDriverArms::results_after`).
        let signal = if self.battle.victory.is_some() {
            legaia_engine_battle::battle_sideband::BATTLE_ENDING
        } else {
            legaia_engine_battle::battle_sideband::BATTLE_RUNNING
        };
        let arms = legaia_engine_battle::battle_sideband::FrameDriverArms::select(
            signal,
            legaia_engine_battle::battle_sideband::FLOW_EXECUTION,
            legaia_engine_battle::battle_sideband::OPENING_DONE,
        );
        // REF: FUN_80046A20
        if arms.results {
            // The body-pair store is not the SM's: the battle draw callback
            // `FUN_80048A08` -> `FUN_8004998C` re-derives every drawn actor's
            // `+0x3C` / `+0x40` whatever `DAT_8007BD71` says, so the posing
            // leader's pair follows the win pose through the whole sequence
            // - and that pair is the focus case 6's battle-over arm frames
            // (`noa_levelup_banner`: Vahn's pair reads `(78, -15)` off a
            // live `(2, -3)`, 38 frames into pose `0x14`). Skipping it left
            // the pair on the killing blow's pose. The node ticks' root
            // motion runs on too: on retail's cadence in the anim pass
            // (`World::tick_battle_anim_pass`), else here.
            // REF: FUN_8004998C, FUN_80047430
            if !self.toggles.battle_sm_frame_cadence {
                for _ in 0..self.battle.anim_pass_vsyncs {
                    self.tick_battle_locomotion();
                }
            }
            self.refresh_drawn_battle_body_pairs();
            // The battle main dispatcher still runs ahead of the sequencer
            // and steps every tracked widget glide (`FUN_801D9BBC` at
            // `0x801D0B2C`) - the result windows' raise among them.
            // REF: FUN_801D9BBC
            let step = self.battle.pass_step();
            if let Some(g) = self.battle.result_windows_glide.as_mut() {
                g.step(step);
            }
            // The last action's closing launches are rows of the same
            // table: the Done band's teardown starts them under twelve
            // units from its end with sixteen to run, so the sequencer's
            // first passes carry them off the screen.
            if let Some(g) = self.battle.target_plaque_glide.as_mut() {
                g.step(step);
            }
            if let Some(c) = self.battle.action_hud_close.as_mut() {
                c.glide.step(step);
            }
            // The message bar a steal or a cast module left up sinks on the
            // same teardown (`0x801E6178..0x801E618C`).
            if let Some(g) = self.battle.message_bar_glide.as_mut() {
                g.step(step);
            }
            self.retire_landed_message_bar();
            self.tick_battle_end_sequence();
            // The sequencer's passes are frames the pacer measures like any
            // other: `FUN_80016B6C` stores each one's cost in the history
            // whatever arm the frame driver ran. The win pose's commit
            // decodes its bank record's `"ME"` stream on its pass (`jal
            // 0x8002B28C` at `0x8004BCC8`), which runs that frame past the
            // step-`4` edge: every PCSX-Redux end film reads the clamp
            // `0x2BC` on the pose's commit pass, step `4` on the next and
            // `3` for the fifteen behind it while the clamp sits in the
            // ring. Unpriced, the hold ran at the fight's step throughout
            // and closed two or three vsyncs ahead of retail's.
            // REF: FUN_80016B6C, FUN_8004AD80
            if step != 0 {
                // The pass opens here and not in the action SM's claim, so
                // the blanks it spans are read off the score from this tick:
                // the track plays on through the end, and its bursts lift
                // single passes of the results hold over a step's edge.
                if self.battle_grounded_in_force() {
                    self.stamp_pass_open_score();
                }
                self.stage_pass_frame_cost();
            }
            return None;
        }

        // Everything already in the battle-event queue belongs to an earlier
        // tick and has been folded once; only this tick's tail may be folded
        // below. See the fold site for what re-folding costs.
        let events_before = self.pending_battle_events.len();

        // Round-open prompt: the flow byte sitting at `TurnPrompt` is the
        // port's `ctx[+0x06] == 0x1E`, and retail reaches it once per round
        // (state `0x14` sets it unconditionally, and the action SM's
        // round-end at `801e67e8` parks the flow back at `0x14`). Swap the
        // freshly opened command session onto its `Begin | Run` phase here so
        // both entry points - the battle's opening turn and every later round
        // boundary - raise it, and a mid-round reopen does not.
        //
        // Ahead of the message-box park below, not after it: retail's own
        // `0x14 -> 0x1E` write happens whether or not a box is up, and the
        // sparring tutorial's very first box (`Select [Begin]`) is queued by
        // the same flow transition - so arming behind the park would leave the
        // player staring at an instruction for a prompt that never appeared.
        // REF: FUN_801D0748 (states 0x14 / 0x1E)
        //
        // Behind the glide stepper, as every state arm is: `FUN_801D0748`
        // calls `FUN_801D9BBC` at `0x801D0B2C`, ahead of its state switch, so
        // a record a state arm spawns draws its spawn pass at `elapsed = 0`.
        // REF: FUN_801D9BBC
        //
        // The commit log's launch glide runs every battle frame, whichever
        // surface owns the pad (`FUN_801D9BBC` is not gated on the flow).
        self.battle.step_commit_log_launch();
        self.battle.step_action_plate_glides();
        let first_round_opened = self.open_first_round_on_pass();
        self.battle.arm_round_open_prompt();
        let names_before = self.battle.intro_names_frames;
        self.battle.step_battle_intro_names();
        // A back attack's round starts on the pass the intro timer expires:
        // `0x0B`'s `ctx[+0x290] == 1` arm stores `0xFE` and runs the sweep
        // and the seeder there (`jal 0x801d88cc` / `jal 0x801da780` at
        // `0x801D0E84..0x801D0E8C`), where the plain arm stores `0x14` and
        // leaves both to the next pass.
        // PORT: FUN_801D0748 (state `0x0B`, `0x801D0E60..0x801D0EB0`)
        let ambush_opened = self.toggles.battle_opening_rand_order
            && names_before > 0
            && self.battle.intro_names_frames == 0
            && self.battle.round_open_pending
            && !self.battle.battle_open_held()
            && self.battle_formation()
                == legaia_engine_battle_vm::battle_formulas::FormationAdvantage::BackAttack;
        if ambush_opened {
            self.battle.round_open_pending = false;
            self.begin_battle_round();
        }
        let first_round_opened = first_round_opened || ambush_opened;
        self.step_battle_intro_lead();
        // The arts-list driver `FUN_801D3444` runs at the top of every
        // command-flow frame (`0x801D0B24`, ahead of the box park): a list
        // window its entry left on screen keeps sliding out.
        self.battle.step_arts_list_window();

        // The sparring hook dispatches only on a pass whose stepper return
        // `ctx[+0x6B2]` reads `0` (`bnez` at `0x801F6BB4`): the prompts the
        // last flow edge emitted register once its glide has landed.
        // REF: FUN_801F6B70
        // Under a rewind's countdown the surface does not move, so the
        // latch holds and nothing new registers until it runs out. A
        // rewind's own prompt goes up with its countdown, below.
        if !self.battle.tutorial_boxes_due.is_empty()
            && !self.battle.tutorial_rewind_due
            && !self.battle.battle_command_pad_held()
            && !self.sparring_rewind_holds()
        {
            self.battle.register_due_tutorial_boxes();
        }

        // The sparring caption and the battle-open formation banner park the
        // entire battle while they are up (the caption is the side-band's
        // `ctx[+0x6B0]` hold, the banner sits under the intro timer). The
        // overlay-967 prompts never reach this queue - they stand and hold
        // nothing - but a wrong-lesson rewind's countdown holds the flow as
        // `ctx[+0x6B0]` does (`World::sparring_rewind_holds`).
        // REF: FUN_801D0748, FUN_801F6B70
        //
        // The stepper itself runs ahead of every hold `FUN_801D0748` takes
        // (`jal 0x801D9BBC` at `0x801D0B2C`; the stepper-return exit at
        // `0x801D0BA0` and the hook's `ctx[+0x6B0]` exit at `0x801D0BDC`
        // both come after it), so the arts entry's chips, pennants and AP
        // plate keep gliding under a hold.
        if self.tick_battle_tutorial_boxes() || self.sparring_rewind_holds() {
            if let Some(session) = self.battle.arts_input.as_mut() {
                session.step_glides();
            }
            // A held pass is still a frame the pacer measures. The opening's
            // formation banner ("Back Attack", "Pre-emptive Attack") holds
            // every pass of the names, and those passes carry the stage
            // load's dear frames out of the ring: unpriced, the ring kept
            // them and the whole banner ran at step `3`. The name timer
            // counts vsyncs, so its length does not move, only its passes.
            // REF: FUN_80016B6C
            self.price_opening_pass();
            return None;
        }
        // The fight's open: retail's flow sits in `0x0A` / `0x0B` under the
        // enemy names and reaches no round until they have gone
        // (`BattleState::battle_open_held`), so nothing below runs either.
        // REF: FUN_801D0748 (flow states `0x0A` / `0x0B`)
        //
        // Its passes are frames the pacer measures like any other
        // (`FUN_80016B6C` stores each frame's cost whatever arm the frame
        // driver ran): the sweep's and the name hold's own cost raises the
        // step for the passes behind them as retail's does. Unpriced, they
        // ran on the default step `2`, where a full party's opening runs `3`
        // for thirty passes after the load, and the fight reached its first
        // round fifteen passes after retail's (`vozz_genesis_tree_songi`).
        // REF: FUN_80016B6C
        if self.battle.round_open_pending {
            self.price_opening_pass();
            return None;
        }

        // Retail-compare debug seed: a capture taken mid-cast starts its cast
        // from the first command prompt, bypassing the pad - once the camera's
        // battle-entry sweep is over, since retail's battle tick opens no
        // prompt under it.
        if self.battle.inflight_seed.is_some()
            && self.battle.command.is_some()
            && self.battle.flow
                == legaia_engine_battle_menus::battle_flow::BattleFlowState::TurnPrompt
            && self
                .battle
                .camera
                .as_ref()
                .is_none_or(|c| c.entry_sweep_counter().is_none())
            && let Some(seed) = self.battle.inflight_seed.take()
        {
            self.dispatch_inflight_seed(seed);
        }
        // The same seam for one Tactical Art: the seat runs the string
        // through the real queue builder from this first prompt.
        if self.battle.inflight_art_seed.is_some()
            && self.battle.command.is_some()
            && self.battle.flow
                == legaia_engine_battle_menus::battle_flow::BattleFlowState::TurnPrompt
            && self
                .battle
                .camera
                .as_ref()
                .is_none_or(|c| c.entry_sweep_counter().is_none())
            && let Some(seed) = self.battle.inflight_art_seed.take()
        {
            self.dispatch_inflight_art_seed(seed);
        }
        // The same seam for a monster caster: the forced cast's seat takes
        // the round's first turn from the prompt.
        if self.battle.forced_monster_cast_at_prompt
            && self.battle.command.is_some()
            && self.battle.flow
                == legaia_engine_battle_menus::battle_flow::BattleFlowState::TurnPrompt
            && self
                .battle
                .camera
                .as_ref()
                .is_none_or(|c| c.entry_sweep_counter().is_none())
            && let Some((seat, _)) = self.battle.forced_monster_cast
        {
            self.battle.forced_monster_cast_at_prompt = false;
            self.dispatch_forced_monster_turn(seat);
        }

        // The menu SM's pre-dispatch gate: while a tracked widget glide is
        // in flight no command state runs, so no surface below reads the pad
        // (`World::battle_command_glide_gate`). It is the menu SM's gate, not
        // the action SM's, so it holds only while a command surface is up.
        // REF: FUN_801D0748 (`0x801D0B2C..0x801D0BA4`)
        let surface_up = self.battle.command.is_some()
            || self.battle.arts_input.is_some()
            || self.battle.arts_menu.is_some()
            || self.battle.spell_menu.is_some()
            || self.battle.item_menu.is_some()
            || self.battle.round_armed;
        if !surface_up && self.battle.pass_step() != 0 {
            self.battle.menu_gate_held = false;
        }
        // The pass that ran `0x14` ran no `0x1E`: the prompt it opened reads
        // its first press on a later pass, which its own glide gates.
        if first_round_opened && surface_up {
            self.battle.menu_gate_held = true;
            self.price_command_surface_frame();
            return None;
        }
        if surface_up && self.battle_command_glide_gate() {
            // The stepper ran ahead of the gate: the arts entry's chips and
            // pennants glide on a held pass too.
            // REF: FUN_801D9BBC
            if let Some(session) = self.battle.arts_input.as_mut() {
                session.step_glides();
            }
            self.price_command_surface_frame();
            return None;
        }
        // A choice the sparring lesson refuses: its surface has landed, so
        // the hook dispatches, and its countdown holds the surface from here
        // on without it having read a press.
        if surface_up && self.battle.arm_due_tutorial_rewind() {
            // The stepper ran ahead of this pass too.
            if let Some(session) = self.battle.arts_input.as_mut() {
                session.step_glides();
            }
            self.input.clear_edges();
            self.price_command_surface_frame();
            return None;
        }
        // `0xFE`'s arm, on the first dispatched pass after its step landed.
        if self.battle.round_armed {
            self.battle.round_armed = false;
            self.begin_round_execution();
        }
        if self.battle.command.is_none()
            && self.battle.arts_input.is_none()
            && self.battle.spell_menu.is_none()
            && self.battle.item_menu.is_none()
        {
            // The word goes to whichever state the pass dispatches
            // (`0x801D0C1C..0x801D0C58`); with no surface to take it the park
            // is emptied unread.
            self.battle.command_pad_buffer = None;
        }

        // A surface below parks the action SM for the tick, and retail's
        // frame on it still runs and stores its cost.
        if self.battle.arts_input.is_some()
            || self.battle.arts_menu.is_some()
            || self.battle.spell_menu.is_some()
            || self.battle.item_menu.is_some()
            || self.battle.command.is_some()
        {
            self.price_command_surface_frame();
        }

        // Player-driven: while the retail-model Arts command input is open
        // the action SM is parked - the per-press entry / review / Begin
        // flow owns the pad until the entered sequence runs (turn cycles)
        // or the player backs out (reopens the command menu).
        if self.battle.arts_input.is_some() {
            self.tick_battle_arts_input();
            return None;
        }

        // Player-driven: while the Arts submenu is open the action SM is
        // parked - drive it from the pad and return until the player runs an
        // art (turn cycles) or backs out (reopens the command menu).
        if self.battle.arts_menu.is_some() {
            self.tick_battle_arts_menu();
            return None;
        }

        // Player-driven: while the spell submenu is open the action SM is
        // parked - drive it from the pad and return until the player casts
        // (turn cycles) or backs out (reopens the command menu).
        if self.battle.spell_menu.is_some() {
            self.tick_battle_spell_menu();
            return None;
        }

        // Player-driven: while the inventory submenu is open the action SM is
        // parked - drive it from the pad and return until the player uses an
        // item (turn cycles) or backs out (reopens the command menu).
        if self.battle.item_menu.is_some() {
            self.tick_battle_item_menu();
            return None;
        }

        // Player-driven: while a command session is open the action SM is
        // parked - drive the command picker from the pad and return without
        // advancing the SM until the player confirms.
        if self.battle.command.is_some() {
            self.tick_battle_command();
            return None;
        }

        // No command session and no submenu open: the action SM owns the
        // frame, which is retail's flow band outside the selection states.
        // Returning to Idle here is what lets the next turn's
        // `open_battle_command` raise the turn-start prompt again.
        if self.battle.tutorial.is_some() {
            self.battle
                .set_battle_flow(legaia_engine_battle_menus::battle_flow::BattleFlowState::Idle);
        }

        // Battle locomotion - the anim tick's root-motion drive
        // (`FUN_80047430`): the attack band's approach walk toward the
        // target and the recovery band's walk back to the seat. On the
        // per-vsync cadence it goes ahead of the SM step below, with the
        // anim tick. On retail's cadence the anim tick runs after the frame
        // driver's pass (`World::tick_battle_anim_pass`, where the order is
        // capture-pinned), so here the tick only marks that the pass reached
        // the anim tick's slot.
        // REF: FUN_80047430 (root-motion term; `World::tick_battle_locomotion`)
        let cadence = self.toggles.battle_sm_frame_cadence;
        self.battle.anim_slot_reached = cadence;
        let anim_vsyncs = if cadence {
            0
        } else {
            self.battle.anim_pass_vsyncs
        };
        for _ in 0..anim_vsyncs {
            self.tick_battle_locomotion();
        }

        // The hit-event driver - the anim tick's per-frame damage-kernel call
        // and its event-path commit (`FUN_80047430` -> `FUN_801EC3E4`). Runs
        // on the cursor the frame tick advanced ahead of this function and
        // ahead of the SM step, retail's order.
        // REF: FUN_80047430 (`0x8004787C..0x800478A4`, `0x80047900..0x80047A44`)
        if anim_vsyncs > 0 {
            self.tick_battle_hit_events();
        }
        self.fold_combo_records();

        // Final Heal sweep (FUN_801e6968): retail runs it in the cleanup
        // state 0x50 *before* the liveness count resolves a wipe. Run it
        // before the SM step so a party member downed late last tick (a
        // monster cast / DoT) is revived before this step's wipe scan, and
        // again after this tick's damage lands (below).
        self.apply_final_heal_revives();

        // One frame of HP-bar ramp. The ramp is the head of the actor anim
        // tick `FUN_80047430` (`0x800474E8..0x80047638`, before the cursor
        // advance), a node of the main-loop pass: it moves a quarter of the
        // accumulator once a **pass**, unscaled by the frame step. On
        // retail's cadence it therefore runs with the anim pass, after the
        // SM (`World::tick_battle_anim_pass`), so a step-`3` fight's readout
        // counts down over three vsyncs a quarter, and the `0x51` settle
        // check reads the previous pass's bar. On the per-vsync cadence it
        // keeps its seat here, ahead of the SM.
        // REF: FUN_80047430
        if !cadence {
            self.tick_battle_hp_bars();
        }

        // The death-spoils caption (HUD element `0x5B`) holds for the rest of
        // the action that raised it (`legaia_engine_battle::battle_steal`).
        self.tick_steal_caption();

        // The cast tick (`FUN_801E09F8`): the census the magic band's exit
        // states read, rebuilt from zero every frame so the gates are
        // measurements rather than latches, then the effect-child drive. Its
        // one caller is the battle draw tick `FUN_800480D8` (`jal
        // 0x801E09F8` at `0x80048130`, in the preamble the frame's first
        // drawn body runs), and the master frame driver `FUN_80016444` runs
        // every list's tick pass (`FUN_8002519C`) ahead of its draw passes
        // (`FUN_8001D140`). So on retail's cadence the cast tick follows the
        // pass's anim walk (`World::tick_battle_anim_pass`): a projectile
        // that lands this pass stages its victim's reaction after that
        // seat's node tick, and the SM reads this pass's census on the next.
        // A battle with no draw behind it measures the census here once.
        // REF: FUN_801E09F8, FUN_800480D8, FUN_80016444, FUN_8002519C, FUN_8001D140
        if self.toggles.battle_sm_frame_cadence {
            self.battle.cast_tick_due = self.battle.anim_pass_vsyncs > 0;
            if self.battle.cast_tick_due {
                self.release_draw_spawns();
            }
            if !self.battle.cast_census_drawn {
                self.tick_battle_cast_census();
            }
        } else {
            self.tick_battle_cast_census();
        }

        // Pre-step snapshot of the attack chain's cursor. The chain consumes
        // one queued swing byte per step it stages (`actor[+0x15]`, bumped at
        // the same site that stages the byte), so a cursor that moved across
        // the step is "this step staged a swing" - the reading the zero-length
        // clip fallback below consumes.
        let chain_actor = self.battle_ctx.active_actor as usize;
        let chain_state_before = self.battle_ctx.action_state;
        let strike_cursor_before = self
            .actors
            .get(chain_actor)
            .map(|a| a.battle.strike_index)
            .unwrap_or(0);

        // Cleanup state `0x50` opens with the Final Heal sweep (`jal
        // 0x801E6968` at `0x801E5C6C`), whose tail hands the Cort fight to its
        // form-transition module once the first form has fallen. The tail
        // parks the SM at `0xFD`, and the state's own advance is guarded on
        // `ctx[+0x07]` still reading `0x50` (`0x801E5F4C..0x801E5F5C`) - so
        // the rest of the `0x50` body runs, the advance does not, and the
        // end-of-action gate `0x5A` whose survivor count would end the fight
        // is never reached.
        // One SM pass a battle frame (`World::battle_sm_pass_due`); the
        // ticks between passes run the per-vsync passes above and below.
        let sm_pass = self.battle_sm_pass_due();
        self.battle.sm_pressed |= self.input.retail_pad().pressed as u16;
        // `World::step_battle` parks the state, ahead of the pass's step.
        if sm_pass && self.battle_ctx.action_state == ActionState::DoneCleanup.as_byte() {
            self.run_boss_transition_arm();
        }

        // The menu SM's gate on the pass grid: every pass runs it, ahead of
        // the action SM (`FUN_80046A20`, `0x80047014` / `0x80047048`).
        let menu_gated = sm_pass && self.battle.step_pass_glide_gate();

        // A finished round's boundary (`RoundFlow::boundary_hold`): the SM
        // holds its passes, and the last one opens the next round - the
        // flow byte's `0x14` dispatch, which the menu SM's gate skips while
        // a glide (the Done band's closing ones, at a round's end) is still
        // live on the pass.
        if self.battle.round_flow.boundary_hold > 0 {
            if sm_pass && !(self.battle.round_flow.boundary_hold == 1 && menu_gated) {
                self.battle.round_flow.boundary_hold -= 1;
                if self.battle.round_flow.boundary_hold == 0 {
                    self.end_battle_round();
                    // A DoT can down the last member of a side; the round
                    // start re-checks before it opens a prompt.
                    self.begin_battle_round();
                }
            }
            return None;
        }

        let outcome = if sm_pass {
            // A shot the last pass handed the camera and no camera step
            // took is that pass's; this pass re-arms its own.
            self.battle.spell_cam = None;
            // A turn change's first pass is retail's gate `0x5A` on the
            // finished seat (`BattleState::turn_gate_seat`).
            let gate = (self.battle.turn_gate_seat.take())
                .filter(|_| self.battle_ctx.action_state == ActionState::Begin.as_byte());
            self.battle.sm_ran_state = Some(match gate {
                Some(_) => ActionState::EndOfAction.as_byte(),
                None => self.battle_ctx.action_state,
            });
            self.battle.sm_ran_frame_height = Some(self.battle.camera_frame_height);
            self.battle.sm_ran_camera_variant = Some(self.battle_ctx.camera_variant);
            self.battle.sm_ran_actor = Some(gate.unwrap_or(self.battle_ctx.active_actor));
            if !matches!(self.battle.sm_ran_state, Some(0x00 | 0x0A | 0x0B)) {
                self.battle.seeded_seat = self.battle.sm_ran_actor;
            }
            let outcome = self.step_battle();
            self.battle.sm_pressed = 0;
            self.battle.sm_ran_target_clip = Some(self.battle_target_clip_tests());
            outcome
        } else {
            StepOutcome::Stay
        };

        // Cast band: fold the owed outcome at retail's seam (the frame the
        // band leaves `0x29`; the summon route folds in its stager).
        self.settle_cast_band(&outcome);

        // The all-pairs separation pass, on the line after the action SM -
        // retail's exact slot (`FUN_80046A20` runs `jal 0x801E295C` then
        // `jal 0x80051078`, every live battle frame).
        // REF: FUN_80051078, FUN_80050BB8 (kernels in
        // `legaia_engine_battle_vm::battle_separation`; driver
        // `World::tick_battle_separation`)
        //
        // The nudge is not scaled by the frame step (neither routine reads
        // `DAT_1F800393`), so it moves a pair a fixed amount a **pass**: on
        // the per-vsync cadence, where the action SM steps every tick, the
        // pass still runs once a battle frame, on the frame's first tick.
        let frame = self.battle_frame_id();
        // A film's inject holds the pass through the action seed's
        // (`BattleState::inject_separation_held`, a harness seat).
        let held = self.battle.inject_separation_held;
        if held && sm_pass && self.battle.sm_ran_state == Some(0x0C) {
            self.battle.inject_separation_held = false;
        }
        if sm_pass && self.battle.separation_frame != Some(frame) {
            self.battle.separation_frame = Some(frame);
            if !held {
                self.tick_battle_separation();
            }
            self.latch_battle_tint_words();
        }

        // Apply this step's damage events (art strikes carry a damage value;
        // the loop owns folding while live, so events are consumed here).
        //
        // Only what **this** tick produced (`events_before` was measured on
        // entry): everything already in the queue has been folded once and is
        // only sitting there so a host can still observe it. Re-folding it
        // applies its HP delta again every frame until the host drains, which
        // for `ApplyArtStrike` is a target losing the same damage on repeat.
        // Both play hosts drain once per simulation tick, so this only bit a
        // driver that drains on redraw - but the queue's contract is "folded
        // once", not "drained promptly".
        self.fold_new_battle_events(events_before);

        // A byte staged this step on an actor that has **no clip** to play
        // it (a clip-less host, or an engine-synthetic clip without an entry
        // head): a zero-length clip. Retail cannot have one - every entry on
        // the disc carries its head - so the port resolves such a byte's
        // hits at stage time, the pre-hit-event pacing, and applies the
        // combo total when the byte is the action's last.
        if chain_state_before == ActionState::AttackChain.as_byte()
            && self.battle_ctx.active_actor as usize == chain_actor
        {
            let (cursor_now, staged) = self
                .actors
                .get(chain_actor)
                .map(|a| (a.battle.strike_index, a.battle.queued_anim))
                .unwrap_or((0, 0));
            if cursor_now > strike_cursor_before && !self.staged_byte_has_clip(chain_actor, staged)
            {
                self.resolve_zero_length_clip_hits(chain_actor as u8, staged);
            }
        }

        // Generic physical attack: deal damage on the strike-landed edge when
        // **the chain itself staged nothing**.
        //
        // The cursor **after** the step is the number of bytes this action's
        // chain staged: the stage site bumps it and the band never rewinds
        // it, and the terminator test reads the new cursor on the same step
        // (`0x801E3998..0x801E39AC`), so a one-swing stream stages its byte
        // and leaves for `0x1F` in one step, from a cursor of `0`. The
        // pre-step cursor therefore reads `0` for a one-swing stream too, and
        // keying on it struck every single-swing monster twice: the swing's
        // own hit off its clip's event frame, and a basic hit on the edge
        // (`battle_map02_lip_kid_strike`: `19` on the `0x1F` edge, then the
        // swing's `50`, where retail lands the swing's `48` alone). A zero
        // post-step count is an actor whose stream was never seeded - a
        // monster whose catalog carries no attack entries (the synthetic
        // catalog), or a synthetic party slot - and that keeps its single
        // edge-triggered application: the AGL-budget swings, resolved as
        // immediate hits and applied as one combo total.
        //
        // The cursor is the seat's the step left acting: a counterattack
        // swap (`0x801E3664..0x801E36DC`) stages the counterer's byte on the
        // same pass, and the attacker it stopped has staged none.
        let strike_cursor_after = self
            .actors
            .get(usize::from(self.battle_ctx.active_actor))
            .map(|a| a.battle.strike_index)
            .unwrap_or(0);
        if let StepOutcome::Transition { from, to } = outcome
            && from == ActionState::AttackChain.as_byte()
            && to == ActionState::AttackRecovery.as_byte()
            && strike_cursor_after == 0
        {
            self.apply_basic_attack();
        }

        // No combo total may outlive the attack band. Retail's ordering makes
        // a stranded total impossible when the stream holds swing entries:
        // a staged byte commits on the playing clip's event frame, after
        // that clip's hit, so every hit but the last swing's lands before the
        // `0x1F` park and the last swing's lands after it - the parked,
        // last-beat hit that subtracts the whole total
        // (`0x801EE984..0x801EEA40`). A last staged entry with no hit event
        // (a clip set a stale or synthetic install put behind the stream)
        // would leave the total on the target with live HP never written,
        // the bar's display short of it, and the `0x51` settle gate
        // (`FUN_801E7250`) holding the band forever. Engine choice: land any
        // such total as the action enters `0x50`.
        //
        // Every door into `0x50`, not just the attack band's: a cast's clip
        // runs the same kernel off its own hit events (`FUN_80047430` calls
        // `FUN_801EC3E4` for every drawn actor while the battle phase is
        // `0xFF`), and the cursor that would land its total is not parked in
        // a cast band. PROT 0955's Terror Scream is the shape: a status-only
        // capture body whose caster clip (`+0x1DA = 8`) carries power bytes,
        // so a monster's cast accumulated 97 on Gala, left `0x71` for `0x50`
        // with live HP never written, and parked `0x51` for good.
        if let StepOutcome::Transition { to, .. } = outcome
            && to == ActionState::DoneCleanup.as_byte()
        {
            let stranded: Vec<u8> = (0..self.actors.len().min(8))
                .filter(|&i| self.actors[i].battle.damage_accum > 0)
                .map(|i| i as u8)
                .collect();
            for t in stranded {
                self.apply_combo_total(t);
            }
        }

        // Expansion boss scripts: immunities and the last stand's
        // catch-all, ahead of the dead-marking (never without a pack).
        self.expansion_boss_frame();
        // Mark the dead so the SM's liveness scan resolves the wipe.
        for a in self.actors.iter_mut() {
            if a.battle.max_hp > 0 && a.battle.hp == 0 {
                a.battle.liveness = 0;
            }
        }

        // Final Heal sweep (FUN_801e6968) over this step's casualties - the
        // engine point closest to retail's state-0x50 "cleanup before the
        // liveness count" placement.
        self.apply_final_heal_revives();

        // Recovery-edge ADVANCE_DONE clear (retail clears this when the
        // recovery animation finishes; we simulate the same edge inline).
        //
        // The second arm is the **stall guard** for the strike-pacing gate.
        // `attack_chain` sets `ADVANCE_DONE` when it stages a swing byte and
        // then holds until the animation system retires it. The engine's anim
        // commit ([`Self::commit_staged_battle_anim`]) does retire it for a
        // clip-less swing - but only through the branch it reaches *after* the
        // `queued_anim == current_anim` early-out, so a staged byte that
        // happens to equal the actor's current anim id never gets there and
        // the chain parks at `AttackChain` (`0x1E`) for the rest of the
        // session. Retire the flag here whenever the id pair has converged and
        // no *staged* clip is in flight, which is exactly the zero-length-swing
        // case; a real strike clip still paces the chain, because the commit
        // sets `battle_staged_anim` when it installs the player and only
        // `tick_battle_animations` clears it at end of clip. The idle / pose
        // player is deliberately not consulted - a pose is not a strike clip,
        // and requiring it to be absent would leave the same park in place on
        // the host that draws poses.
        let attacker = self.battle_ctx.active_actor as usize;
        if attacker < self.actors.len()
            && self.actors[attacker]
                .battle
                .flag_bits
                .has(ActorFlags::ADVANCE_DONE)
        {
            let a = &self.actors[attacker];
            let converged_idle =
                a.battle_staged_anim.is_none() && a.battle.queued_anim == a.battle.current_anim;
            // Only the converged, clip-less case. `AttackRecovery` itself
            // must NOT release the latch: retail's `0x1F` waits for the last
            // staged byte to commit at the playing clip's boundary
            // (`0x801E3AEC..0x801E3AF8`), and releasing it here dropped that
            // byte - a two-swing queue played one swing.
            if converged_idle {
                self.actors[attacker]
                    .battle
                    .flag_bits
                    .clear(ActorFlags::ADVANCE_DONE);
            }
        }

        // Cast-animation completion edge, the sibling of the clear above.
        //
        // `MagicSustain` (`0x2B`) holds while the caster's `spell_iter`
        // (`actor+0x1FA`) is non-zero, and the SM itself only ever *sets* it -
        // retail's cast-animation system is what counts it back down. The
        // port has no such driver, so a cast parked the action SM forever:
        // any battle in which a monster (or a party member) cast a spell
        // stopped dead, which is most real encounters. Retire it on the frame
        // the state is reached, exactly as the recovery edge above retires
        // `ADVANCE_DONE`.
        //
        // Retail's counter-down is the anim commit `FUN_8004AD80`
        // (`0x8004B06C..0x8004B07C`, `+0x1FA -= 1` when non-zero), which runs
        // at a clip boundary: the latch `0x2A` raises drops when the cast
        // clip it staged re-commits at its end, so `0x2B` lasts the clip and
        // the cast-effect driver films it all that while
        // (`battle_gimard_tail_fire_a` is parked there). The retire waits for
        // that boundary: no one-shot clip still in flight on the caster.
        // `MagicAnimChain` (`0x2A`) takes its next `(clip, shot)` pair only
        // once the same latch is down, so a chain longer than one pair
        // parks there the same way.
        if self.battle_ctx.action_state == ActionState::MagicSustain.as_byte()
            || self.battle_ctx.action_state == ActionState::MagicAnimChain.as_byte()
        {
            let caster = self.battle_ctx.active_actor as usize;
            if let Some(a) = self.actors.get_mut(caster) {
                let clip_in_flight = a
                    .battle_animation
                    .as_ref()
                    .is_some_and(|p| !p.finished() && !p.is_looping());
                if !clip_in_flight {
                    a.battle.spell_iter = 0;
                }
            }
        }

        // Summon-band settle glue, three siblings of the MagicSustain retire
        // above (reached by the SummonFlute items `0x98`/`0x99`, whose
        // `item_seed_band` stages `sub_route = 9`):
        //
        // * `SummonFadeIn` (`0x33`) waits on the caster's `+0x1F5`, which is
        //   the **effect-script cursor** of the invoke clip: the battle
        //   effect-script walker `FUN_801DEA50` bumps it as each record fires
        //   on its frame, so the flash-in lands when the clip's first record
        //   does ([`summon_windup_cue`]).
        // * `SummonActorFreeze` (`0x2B`-family `0x35`) waits for the caster's
        //   invoke clip (queued id 9) to converge back to idle. With a real
        //   action-clip bank the one-shot's end converges it
        //   (`tick_battle_animations`); a clip-less actor never converges, so
        //   settle it here exactly as the zero-length-swing arm does.
        // * `summon_invoke` parks `ctx.menu_open = 1` (retail's cast-menu
        //   latch, cleared by the menu system); the release lives at the top
        //   of this function - reaching the SM step means no engine menu
        //   session is open - so the `0x51` gate and `QueuedFromMenu` see it
        //   down. The `anim_cue` latch is dropped at `EndOfAction` below.
        if self.battle_ctx.action_state == ActionState::SummonFadeIn.as_byte() {
            let caster = self.battle_ctx.active_actor as usize;
            if let Some(a) = self.actors.get_mut(caster) {
                a.battle.anim_cue = summon_windup_cue(a);
            }
        }
        if self.battle_ctx.action_state == ActionState::SummonActorFreeze.as_byte() {
            let caster = self.battle_ctx.active_actor as usize;
            if let Some(a) = self.actors.get_mut(caster)
                && a.battle_staged_anim.is_none()
            {
                a.battle.queued_anim = 0;
                a.battle.current_anim = 0;
            }
        }
        if self.battle_ctx.action_state == ActionState::EndOfAction.as_byte() {
            let caster = self.battle_ctx.active_actor as usize;
            if let Some(a) = self.actors.get_mut(caster) {
                a.battle.anim_cue = 0;
            }
        }

        // An escape spell that folded this tick (Warp and its item twins
        // land here through the band) ends the encounter now - no loot, no
        // game-over - the way the item path does on its own fold.
        if self.battle.escaped && self.mode == SceneMode::Battle {
            // Through the escape teardown's fade + exit hold, like the item
            // path - not the instant finish the results sequencer retired.
            self.battle.end = Some(BattleEndCause::Escaped);
            self.begin_battle_end_sequence();
            return Some(outcome);
        }

        self.cycle_battle_turn();

        if matches!(outcome, StepOutcome::BattleComplete) {
            // Retail does not leave the battle on the frame the wipe scan
            // raises the signal: the results sequencer holds the scene for
            // the load window, the result screen and the exit fade first.
            self.begin_battle_end_sequence();
        }
        Some(outcome)
    }

    /// One vsync of the side-band applier's stage byte (see the call in
    /// [`Self::live_battle_tick`]): a fresh seed arms the read time off its
    /// base `ctx[+0x277]`, and the byte drops once that has run out.
    ///
    /// A timing model of `FUN_801F12D0`'s stage byte for its reads, not their
    /// code: retail drops `ctx[+0x276]` as each slot's read and `LoadImage` uploads
    /// finish; this counts down a measured read cost per slot
    /// ([`legaia_engine_battle_vm::battle_action::SIDEBAND_SLOT_READ_VSYNCS`]).
    /// The slot count it reads is the ported slice
    /// (`battle_action::sideband_slot_count`).
    ///
    /// The applier opens on the drive word: while a CD-XA one-shot sounds
    /// (`_DAT_8007BC20 >= 2`, `slti v0,v0,0x2` / `bne` at `0x801F12E4`) it
    /// stores stage `1` and returns (`0x801F12F0..0x801F1300`), so a read in
    /// flight restarts from its base slot once the clip ends and no stream
    /// load starts over a sounding clip. Its caller `FUN_801F17F8` runs it only
    /// while the stage is up (`0x801F180C..0x801F181C`), so a clip outside a
    /// read raises nothing. The port's stand-in re-seeds its read time the
    /// same way ([`crate::world::AudioState::battle_xa_busy_frames`] is the
    /// word).
    // PORT: FUN_801F12D0 (`0x801F12D0..0x801F1300`, the drive-word hold)
    // REF: FUN_801F17F8 (the caller's stage gate)
    fn tick_sideband_token(&mut self) {
        if self.battle_ctx.menu_open == 0 {
            self.casting.sideband_read_left = None;
            self.casting.sideband_turn_passes = None;
            return;
        }
        if let Some(st) = self.casting.sideband_turn_passes {
            if !st.summon {
                let now = self.clock.display_frames;
                let frame = Some(self.battle_frame_id());
                if self.battle.sm_pass_frame != frame && st.frame != frame {
                    if let Some(walk) = self.casting.sideband_turn_passes.as_mut() {
                        walk.frame = frame;
                    }
                    self.step_sideband_passes(now);
                }
            }
            return;
        }
        if self.audio.battle_xa_busy_frames != 0 {
            self.casting.sideband_read_left = None;
            return;
        }
        let base = self.battle_ctx.summon_frame_idx;
        let seat = self.casting.sideband_first_seek_seat;
        let left = self.casting.sideband_read_left.get_or_insert_with(|| {
            use legaia_engine_battle_vm::battle_action as ba;
            match seat {
                Some(seek) => ba::sideband_token_vsyncs_on(base, seek),
                None => ba::sideband_token_vsyncs(base),
            }
        });
        *left = left.saturating_sub(1);
        if *left == 0 {
            self.battle_ctx.menu_open = 0;
            self.casting.sideband_read_left = None;
        }
    }

    /// One applier step of a turn pick's seed, on the first tick of each
    /// battle pass. The step stands for the applier at the end of the pass
    /// before: retail runs `FUN_801F12D0` after the action SM, so the SM of a
    /// pass reads the stage the previous pass's applier left, and the pass
    /// whose applier saw the last slot land still holds the `0x51` floor. A
    /// CD-XA clip in flight puts the slot back to its request, as the
    /// vsync-counted token restarts.
    ///
    /// PORT: FUN_801F12D0 (the turn seed's stage walk, on passes)
    fn step_sideband_passes(&mut self, now: u64) {
        let sounding = self.audio.battle_xa_busy_frames != 0;
        let seeks = self.toggles.battle_cd_timing
            != legaia_engine_battle_loop::frame_clock::CdTiming::PcsxRedux;
        let loading = self.battle.loader_walk.is_some();
        let base = self.battle_ctx.summon_frame_idx;
        // Over `5378` recorded passes under a read, every one the rule names
        // late ran late; a turn's seed keeps the plain count.
        let track = self.battle.retail_step_track.as_ref();
        let late = match track.filter(|t| t.armed()) {
            Some(t) => t.late_vsyncs(),
            None => self.battle.late_vsyncs,
        };
        let tracked = track.is_some_and(|t| t.armed());
        let stage_seat = self.casting.sideband_stage_seat;
        let mut raw_slot_copied = false;
        let Some(st) = self.casting.sideband_turn_passes.as_mut() else {
            return;
        };
        if st.starts[0] != Some(now) {
            // The applier of the pass that just ended: it finds the slot the
            // transfer SM saw on the pass before it.
            let older = st.starts[1];
            st.starts = [Some(now), st.starts[0]];
            // That applier read the drive word at its own pass's start.
            // PCSX-Redux's windows are timed against the pass behind it.
            let before = st.sounding.replace(sounding);
            let xa_busy = if seeks {
                before.unwrap_or(sounding)
            } else {
                sounding
            };
            if loading {
                // The loader has not reached its call of the applier
                // (`jal 0x801F17F8` at `0x80052750`).
                st.request = now;
                st.issue = None;
            } else if xa_busy {
                st.request = now;
                st.issue = None;
                if st.summon {
                    // `li v0,1` / `sb v0,0x276` (`0x801F12F0..0x801F1300`):
                    // the whole group streams again from its base slot.
                    st.slots_left =
                        legaia_engine_battle_vm::battle_action::sideband_slot_count(base);
                    st.lba = legaia_engine_battle_vm::battle_action::sideband_slot_lba(base);
                }
            } else {
                // The transfer SM issues the read on the pass after the
                // request's (phase `0` steps on behind the request, phase
                // `1` reads).
                if st.issue.is_none() && now > st.request {
                    st.issue = Some(now);
                    st.issue_late = late;
                }
                if let (Some(o), Some(i)) = (older, st.issue)
                    && legaia_engine_battle_vm::battle_action::sideband_turn_slot_landed(
                        o + if st.summon || tracked {
                            late.saturating_sub(st.issue_late)
                        } else {
                            0
                        },
                        i + u64::from(st.seek),
                        legaia_engine_battle_vm::battle_action::sideband_slot_read_milli(
                            st.head, st.lba,
                        ),
                    )
                {
                    st.slots_left = st.slots_left.saturating_sub(1);
                    // The third of four slots is the raw one, copied out by
                    // the applier itself. A turn seed's step stands for the
                    // pass before, whose price is already pushed, and no
                    // turn seeds a four-slot base.
                    raw_slot_copied = st.summon
                        && st.slots_left == 1
                        && legaia_engine_battle_vm::battle_action::sideband_slot_count(base) == 4;
                    // The next slot's request is that applier's next pass.
                    st.request = now;
                    st.issue = None;
                    // Only the first slot seeks in from the clip band.
                    st.seek = 0;
                    st.lba += legaia_engine_battle_vm::battle_action::SIDEBAND_SLOT_SECTORS;
                    st.head = st.head.map(|_| st.lba);
                }
            }
            // A film's own stage names the pass it falls on; the walk above
            // still times the slots, whose sectors the frame cost counts.
            if let Some(vsyncs) = stage_seat.filter(|_| st.summon) {
                st.slots_left = if now - st.seed >= u64::from(vsyncs) {
                    0
                } else {
                    st.slots_left.max(1)
                };
            }
        }
        let dropped = st.slots_left == 0;
        let applier_pass = st.starts[1];
        if raw_slot_copied {
            let (pcsx, console) = legaia_engine_battle_loop::grounded_cost::RAW_SLOT_COPY_CYCLES;
            self.battle.uncounted_cycles += pcsx;
            self.battle.uncounted_console_cycles += console;
        }
        if dropped {
            self.battle.sideband_dropped_in = applier_pass;
            self.battle_ctx.menu_open = 0;
            self.casting.sideband_turn_passes = None;
            self.casting.sideband_read_left = None;
        } else {
            self.casting.sideband_read_left = Some(1);
        }
    }

    /// Start the applier's pass walk for the stage a summon invoke (`0x32`)
    /// raised on this tick. The applier
    /// runs behind the action SM, so it requests the first slot on the
    /// invoke's own pass: the pass the last claimed frame start names. The
    /// first slot of a `summon.dat` base seeks in from the clip band
    /// ([`legaia_engine_battle_vm::battle_action::SIDEBAND_FIRST_SLOT_SEEK_VSYNCS`]).
    fn seed_sideband_summon_passes(&mut self) {
        use legaia_engine_battle_vm::battle_action as ba;
        if !(self.toggles.battle_sideband_turn_passes && self.toggles.battle_sm_frame_cadence) {
            return;
        }
        let Some(at) = self.battle.frame_start_ticks[0] else {
            return;
        };
        let base = self.battle_ctx.summon_frame_idx;
        // A film's own drive seat stands in for either timing's. The read
        // `0x32` waited on was the cast's module, so the head stands there.
        let seat = self.casting.sideband_first_seek_seat;
        let head = (seat.is_none()
            && self.toggles.battle_cd_timing
                != legaia_engine_battle_loop::frame_clock::CdTiming::PcsxRedux)
            .then_some(legaia_engine_battle_vm::battle_cd_drive::CAST_MODULE_LBA);
        let seek = if base & 0x80 != 0 && head.is_none() {
            seat.unwrap_or(ba::SIDEBAND_FIRST_SLOT_SEEK_VSYNCS)
        } else {
            0
        };
        self.casting.sideband_turn_passes = Some(
            legaia_engine_battle_loop::cast_fx_state::SidebandTurnPasses {
                slots_left: ba::sideband_slot_count(base),
                sounding: None,
                request: at,
                seed: at,
                issue: None,
                starts: [Some(at), None],
                summon: true,
                seek,
                head,
                lba: ba::sideband_slot_lba(base),
                issue_late: 0,
                frame: None,
            },
        );
        self.casting.sideband_read_left = Some(1);
    }

    /// PROT 0929's opening cut, landed with the camera walker as its pass
    /// closes
    /// ([`legaia_engine_cast::cast_module_camera::ModuleCamState::land_mule_cut`]).
    pub(in crate::world) fn land_mule_opening_cut(&mut self) {
        let mule = self
            .casting
            .summon_stager
            .as_ref()
            .and_then(|st| self.cast_module_for(st.spell_id))
            == Some(929);
        if mule && matches!(self.casting.module_phase, 1 | 2) && self.battle_sm_pass_due_next_tick()
        {
            let step = self.battle_frame_step();
            self.casting.module_cam.land_mule_cut(step);
        }
    }

    /// The applier's step of a summon invoke's stage, at its own place: the
    /// end of the pass, so the stage it drops is down for the whole of the
    /// next one. A module's seek arm is what reads the difference. The pass
    /// that finds the stage down calls `CdlSetloc` inside itself, behind the
    /// frame driver's `rand()` and its own timer, and blocks there: that pass
    /// draws and drains once and leaves the arm when the drive lets it go. The
    /// port holds the frame ahead of the pass
    /// ([`Self::cast_drive_blocks_frame`]) and runs the whole pass after it,
    /// which is the same pass only if the stage is already down when it opens.
    /// Dropped inside a pass, the arm ran that pass, held, and ran another.
    ///
    /// Every PCSX-Redux recording of a four-slot base reads this law: the
    /// stage falls on a pass (vsync `458` at step `1` on `0x9D`, `459` at step
    /// `2` on `0x9A`, `0x9C` and `0xA0`) and the arm leaves on the very next.
    ///
    // PORT: FUN_801F12D0 (the summon seed's stage walk, on passes)
    pub(in crate::world) fn close_sideband_summon_pass(&mut self) {
        if self.mode != legaia_engine_mode::mode::SceneMode::Battle
            || self.battle_ctx.menu_open == 0
        {
            return;
        }
        if self.casting.sideband_turn_passes.is_none() && self.casting.sideband_read_left.is_none()
        {
            self.seed_sideband_summon_passes();
        }
        if self.battle_sm_pass_due_next_tick()
            && self
                .casting
                .sideband_turn_passes
                .is_some_and(|st| st.summon)
        {
            self.step_sideband_passes(self.clock.display_frames + 1);
        }
    }

    /// `FUN_8003DE7C(1) != 0` on the retail path: a **data** stream read is
    /// in flight (the stream queue's `gp+0x988`, `0x8003DF70..0x8003DF78`).
    /// The battle's stream reads are the side-band applier's, which the port
    /// stands in for with [`legaia_engine_battle_loop::cast_fx_state::CastFxState::sideband_read_left`].
    /// A CD-XA one-shot is not a data read and does not hold the poll: the
    /// poll's `gp+0x91C` countdown is read only behind `0x8007BA70 != 0`,
    /// which every retail capture holds at `0`. The clip's own lifetime is
    /// the drive word `0x8007BC20` ([`crate::world::AudioState::battle_xa_busy_frames`]).
    ///
    /// REF: FUN_8003DE7C
    pub(in crate::world) fn battle_stream_read_in_flight(&self) -> bool {
        self.casting.sideband_read_left.is_some()
    }

    /// Queue one CD-XA clip start and hold the modelled drive busy for its
    /// read span (`dur` vsyncs - see [`crate::world::AudioState::battle_xa_busy_frames`]).
    /// REF: FUN_8003D53C
    pub(in crate::world) fn push_battle_xa_cue(
        &mut self,
        cue: legaia_engine_system::sound_state::XaVoiceClip,
    ) {
        self.audio.battle_xa_busy_frames = cue.duration_sectors.min(u16::MAX as u32) as u16;
        self.arm_battle_xa_load_window(false);
        self.audio.battle_xa_frame_load = true;
        self.audio.battle_xa_poll_load = true;
        self.audio.battle_xa_cue_frame = Some(self.battle_frame_id());
        self.audio.battle_xa_poll_wait = None;
        self.time_funnel_clip(cue.clip, cue.duration_sectors);
        self.hold_seeking_drive_word(cue.clip);
        self.stand_voice_seek_head_on_clip(cue.clip);
        self.audio.battle_xa_cues.push(cue);
    }

    /// The battle module pager's queue stops a clip that is still armed.
    ///
    /// `FUN_8003EC70` loads through `FUN_8003E800`, which calls the stop
    /// `FUN_8003ED04(0)` whenever the clip starter's armed word `gp+0x928`
    /// is set (`0x8003E840..0x8003E850`). The starter `FUN_8003D53C` sets it
    /// with the clip (`0x8003D6F4`) and the read callback's stop
    /// `FUN_8003EE00` clears it where the read passes the clip's end
    /// (`0x8003EE18`), so it lives as long as the drive word
    /// ([`crate::world::AudioState::battle_xa_busy_frames`]). The stop
    /// pauses the drive (`FUN_8005C160(9, 0, 0)`, `CdlPause`), zeroes the
    /// drive word `gp+0x908` (`0x8003ED28`) and the armed word
    /// (`0x8003ED98`): the line goes silent and its polls stop loading the
    /// frames after. In battle the pager always loads (its game-mode test
    /// `0x8003ECA0..0x8003ECB0` drops the loaded id), so a capture or a
    /// summon that pages its module while a clip still sounds cuts it.
    ///
    /// `LEGAIA_DIAG_S5E_PAGER_KEEPS_CLIP` keeps the clip (the port before).
    ///
    /// PORT: FUN_8003E800 (`0x8003E840..0x8003E850`, the stop on an armed clip)
    /// REF: FUN_8003ED04, FUN_8003EC70, FUN_8003D53C, FUN_8003EE00
    pub(in crate::world) fn battle_pager_stops_clip(&mut self) {
        if self.audio.battle_xa_busy_frames == 0 && self.audio.battle_xa_cues.is_empty() {
            return;
        }
        if std::env::var_os("LEGAIA_DIAG_S5E_PAGER_KEEPS_CLIP").is_some() {
            return;
        }
        if let Some(path) = std::env::var_os("LEGAIA_DIAG_S5E_PAGER_LOG") {
            use std::io::Write as _;
            let mut f = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .expect("pager log");
            let _ = writeln!(
                f,
                "pager stops clip: busy {} load {} retail_left {} cue_frame {:?} frame {} st {:#04x} queued {} film {:?}",
                self.audio.battle_xa_busy_frames,
                self.audio.battle_xa_load_frames,
                self.audio.battle_xa_retail_left,
                self.audio.battle_xa_cue_frame,
                self.battle_frame_id(),
                self.battle_ctx.action_state,
                self.audio.battle_xa_cues.len(),
                std::env::args()
                    .skip_while(|a| a != "--screenshot")
                    .nth(1)
                    .or_else(|| std::env::var("LEGAIA_DIAG_CAST_SEQ").ok()),
            );
        }
        // A request still queued this tick started and stopped inside it.
        self.audio.battle_xa_cues.clear();
        self.audio.battle_xa_busy_frames = 0;
        self.audio.battle_xa_load_frames = 0;
        self.audio.battle_xa_load_short = 0;
        self.audio.battle_xa_retail_left = 0;
        self.audio.battle_xa_frame_load = false;
        self.audio.battle_xa_poll_load = false;
        self.audio.battle_xa_cue_frame = None;
        self.audio.battle_xa_poll_wait = None;
        self.audio.battle_xa_start_cycles = None;
        self.audio.battle_xa_stop = true;
    }

    /// An engine seat index in **retail's** actor-table index space: party
    /// `0..=2`, monsters `3..=7`. The engine compacts monster seating to
    /// `party_count..`, so any retail kernel that switches on "is this index a
    /// party slot" needs the re-based value, not the seat.
    pub(in crate::world) fn retail_actor_category(&self, slot: u8) -> u8 {
        // Capped at `7`: the category byte names an actor-table row.
        self.battle_seat_map().retail(slot).get().min(7)
    }

    /// Inverse of [`Self::retail_actor_category`].
    pub(in crate::world) fn engine_slot_of_retail_category(&self, category: u8) -> u8 {
        let seats = self.battle_seat_map();
        if category < 3 {
            category
        } else {
            seats.engine(category).unwrap_or(category)
        }
    }

    /// Resolve the slot a strike from `attacker` should land on. The armed
    /// [`battle::BattleActor::active_target`] is **authoritative** whenever it
    /// names a living actor - on either band, the attacker's own included.
    ///
    /// Retail's melee resolver `FUN_801EC3E4` fetches the target actor as
    /// `actor_table[+0x1DD]` with no side test at all (`overlay_0898` dump,
    /// `0x801EC5A8..0x801EC5B4`: `andi v0,s4,0xff; sll v0,v0,2; addu s3,v0,a2;
    /// lw a3,0(s3)` where `s4` is the `+0x1DD` byte loaded at `0x801EC450`).
    /// The confuse retarget (`FUN_801E7320`, [`Self::resolve_monster_target`])
    /// depends on that: it rewrites `+0x1DD` onto the *caster's own* band, and
    /// an opposing-side clamp here silently discarded the rewrite, making the
    /// whole confuse mechanic inert at the point it is felt.
    ///
    /// The [`Self::first_living_opponent_of`] fallback survives only as the
    /// port-side safety net for a target that is unset-dead or out of the
    /// table - every retail arming path writes `+0x1DD` before the SM strikes.
    ///
    /// REF: FUN_801EC3E4 (target = `actor_table[+0x1DD]`, no side clamp)
    /// REF: FUN_801E7320 (the confuse retarget this must not discard)
    fn resolve_attack_target(&self, attacker: u8) -> Option<u8> {
        if let Some(a) = self.actors.get(attacker as usize) {
            let t = a.battle.active_target;
            if self
                .actors
                .get(t as usize)
                .is_some_and(|x| x.battle.liveness != 0)
            {
                return Some(t);
            }
        }
        self.first_living_opponent_of(attacker)
    }

    /// True if `slot` is out of the fight for wipe-detection purposes: either
    /// downed (`liveness == 0`, i.e. KO / Faint) or petrified (Stone counts as
    /// defeated even though the actor's `liveness` stays non-zero). A petrified
    /// member is still a valid target ("distraction") - this only governs the
    /// party-/monster-wipe checks, not target selection.
    ///
    /// Stone is the `+0x16E` word's bit `0x4`, whoever wrote it: the turn
    /// picker's side scans (`andi v0,v0,0x4` at `0x801DADB4` / `0x801DAE3C`)
    /// test the word, so a Stone a cast wrote into the raw half counts as
    /// surely as one the status tracker holds.
    pub(crate) fn actor_effectively_defeated(&self, slot: u8) -> bool {
        self.actors
            .get(slot as usize)
            .is_none_or(|a| a.battle.liveness == 0)
            || self.raw_status_word(slot) & STONE_WORD_BIT != 0
    }

    /// The per-round status-`0x400` waker retail's action-SM state `0xFF`
    /// tail-calls (`jal 0x801f45a4` at `801e680c`).
    ///
    /// Retail sweeps the seven battle-actor slots and, for each **live** actor
    /// whose `+0x16E` carries bit `0x400`, draws one RNG sample and clears the
    /// bit on a 1-in-8 hit. `0x400` is **Numb** (the icon ladder's sprite
    /// `0x1D`), so this is how Numb wears off between rounds; the other way
    /// is a hit's `0x0F80` strip. The port keeps the word in two halves -
    /// `BattleActor::field_flags` and the status tracker - and the sweep reads
    /// and clears both. The RNG is drawn only for a live afflicted actor;
    /// stepping the stream for an empty or unafflicted slot would desync it.
    ///
    /// Public as the seam the retail-kernel differential drives.
    ///
    /// PORT: FUN_801F45A4 (the caller-side slot sweep)
    pub fn tick_status_0x400_wakes(&mut self) {
        use legaia_engine_battle_vm::battle_formulas::{STATUS_BIT_0X400, status_0x400_wakes};
        use legaia_engine_battle_vm::status_effects::StatusKind;
        // Retail's `&DAT_801C9370` sweep runs seven slots.
        const RETAIL_ACTOR_SLOTS: usize = 7;
        let n = self.actors.len().min(RETAIL_ACTOR_SLOTS);
        for slot in 0..n {
            // The word is one in retail: the raw half a cast wrote and the
            // Numb a hit's status arm left in the tracker both carry `0x400`.
            let status = self.raw_status_word(slot as u8);
            let alive = self.actors[slot].battle.liveness != 0;
            if !alive || status & STATUS_BIT_0X400 == 0 {
                continue;
            }
            let roll = self.next_rand() as u16;
            if status_0x400_wakes(status, alive, || roll).is_some() {
                self.actors[slot].battle.field_flags &= !STATUS_BIT_0X400;
                self.battle
                    .status_effects
                    .cure(slot as u8, StatusKind::Numb);
            }
        }
    }

    /// The party half of the per-frame actor pass `FUN_8004CE2C`: the
    /// Maximum AP pin and the guard accessories' clear, one walk over the
    /// party seats on every battle frame.
    ///
    /// For each seat a living wearer of Maximum AP (record `+0xF8` bit
    /// `0x400`) has its gauge `+0x170` set to `100`; then a non-zero status
    /// word loses every bit its guards cover
    /// ([`legaia_engine_battle_vm::status_effects::guard_sweep_word`]). The
    /// guard half has no HP test, so a fallen member is cleared too.
    ///
    /// This is what makes a guard work in retail: the melee status arms
    /// (Venom, Toxic, Curse), an enemy special's Venom and Toxic and a cast's
    /// raw bits are all written whatever the target wears. The port keeps the
    /// word in two halves, and the sweep clears both. The tracker's copy goes
    /// without a cured event, since the guard means it never took hold.
    ///
    /// Retail reaches it by a tail call from `FUN_8004DA00`
    /// (`jal 0x8004ce2c` at `0x8004DC4C`), the battle template's tick that
    /// every path through it ends in; the record mirror `+0x6F6` it also
    /// stores has no counterpart in the port.
    ///
    /// Public as the seam the retail-kernel differential drives.
    ///
    /// PORT: FUN_8004CE2C (`0x8004CE6C..0x8004D018`, the party walk)
    pub fn tick_battle_passive_sweep(&mut self) {
        use legaia_engine_battle_vm::status_effects::{
            MAXIMUM_AP_GAUGE, MAXIMUM_AP_WORD1_BIT, guard_sweep_word,
        };
        let seats = usize::from(self.party.party_count).min(self.actors.len());
        for seat in 0..seats {
            let word0 = self.party_ability_word(seat);
            let word1 = self.party_ability_word_f8(seat);
            let a = &mut self.actors[seat].battle;
            if a.hp != 0 && word1 & MAXIMUM_AP_WORD1_BIT != 0 {
                a.spirit_gauge = MAXIMUM_AP_GAUGE;
            }
            let word = self.raw_status_word(seat as u8);
            let cleared = word & !guard_sweep_word(word, word0);
            if cleared == 0 {
                continue;
            }
            self.actors[seat].battle.field_flags &= !cleared;
            let kinds: Vec<_> = self
                .battle
                .status_effects
                .statuses(seat as u8)
                .iter()
                .filter(|s| s.display_bit() & cleared != 0)
                .map(|s| s.kind)
                .collect();
            for kind in kinds {
                self.battle.status_effects.strip(seat as u8, kind);
            }
        }
    }
}

/// Re-encode a decoded [`legaia_art::ArtPower`] into the power byte the
/// damage kernel reads (`0x801EC494`): the inverse of
/// [`legaia_art::PowerByte::from_byte`] over the admitted band `0x0C..=0x1F`
/// (five multiplier tiers x UDF / LDF x the plain / alt range). Used only by
/// the zero-length-clip fallback, which walks an art record's decoded power
/// list where a real clip would carry the raw run in its entry head.
fn power_byte_of(ap: legaia_art::ArtPower) -> u8 {
    use legaia_art::PowerTarget;
    let tier = match ap.multiplier {
        12 => 0,
        18 => 1,
        20 => 2,
        22 => 3,
        _ => 4,
    };
    let base = match (ap.alt_range, ap.target) {
        (false, PowerTarget::Udf) => 0x16,
        (false, PowerTarget::Ldf) => 0x1B,
        (true, PowerTarget::Udf) => 0x0C,
        (true, PowerTarget::Ldf) => 0x11,
    };
    base + tier
}

/// Where a party seat's HP readout comes to rest: live HP (`+0x14C`) less
/// the melee combo total still banked on the seat (`+0x00`), floored at zero
/// as the end-of-combo write floors it (`0x801EEA10..0x801EEA3C`). With no
/// combo in flight it is live HP.
///
/// REF: FUN_801EC3E4 (the bank the readout runs ahead of)
fn readout_rest(hp: u16, banked: u32) -> u16 {
    u16::try_from(u32::from(hp).saturating_sub(banked)).unwrap_or(0)
}

#[cfg(test)]
mod power_byte_tests {
    use super::*;

    #[test]
    fn power_byte_of_inverts_the_decoder_over_the_admitted_band() {
        for b in 0x0Cu8..=0x1F {
            let legaia_art::PowerByte::Damage(ap) = legaia_art::PowerByte::from_byte(b) else {
                panic!("{b:#x} is in the damage band");
            };
            assert_eq!(power_byte_of(ap), b, "round trip of {b:#x}");
        }
    }
}

#[cfg(test)]
mod melee_cue_tests;

#[cfg(test)]
mod sideband_hold_tests {
    use crate::world::World;

    /// `FUN_801F12D0`'s head: a sounding one-shot (`_DAT_8007BC20 >= 2`)
    /// puts the stage back to `1`, so the read starts over once the clip ends.
    #[test]
    fn a_side_band_read_restarts_behind_a_sounding_clip() {
        let mut w = World::new();
        w.battle_ctx.menu_open = 1;
        w.casting.sideband_read_left = Some(3);
        w.audio.battle_xa_busy_frames = 10;
        w.tick_sideband_token();
        assert_eq!(w.battle_ctx.menu_open, 1, "the stage stays up");
        assert_eq!(w.casting.sideband_read_left, None, "the read restarts");
        w.audio.battle_xa_busy_frames = 0;
        w.tick_sideband_token();
        let seeded = w.casting.sideband_read_left.expect("re-seeded");
        assert!(seeded > 3, "the whole read again: {seeded}");
    }

    /// With no clip sounding the stand-in counts down as before.
    #[test]
    fn a_side_band_read_runs_with_the_drive_word_clear() {
        let mut w = World::new();
        w.battle_ctx.menu_open = 1;
        w.casting.sideband_read_left = Some(2);
        w.tick_sideband_token();
        assert_eq!(w.casting.sideband_read_left, Some(1));
        w.tick_sideband_token();
        assert_eq!(w.battle_ctx.menu_open, 0);
    }

    /// A read is timed on the wall clock: a vsync a pass needed past its step
    /// counts toward a summon's slot, and not toward a turn's.
    #[test]
    fn a_late_pass_brings_a_summon_slot_in_sooner() {
        let landed = |summon: bool, late: u64| {
            let mut w = World::new();
            w.battle_ctx.menu_open = 1;
            w.casting.sideband_turn_passes = Some(
                legaia_engine_battle_loop::cast_fx_state::SidebandTurnPasses {
                    slots_left: 1,
                    sounding: None,
                    request: 99,
                    seed: 99,
                    issue: Some(100),
                    // The poll's pass stands `25` ticks past the issue, under
                    // the read's `25.6` vsyncs.
                    starts: [Some(127), Some(125)],
                    summon,
                    seek: 0,
                    head: None,
                    lba: 0,
                    issue_late: 0,
                    frame: None,
                },
            );
            w.battle.late_vsyncs = late;
            w.step_sideband_passes(129);
            w.battle_ctx.menu_open == 0
        };
        assert!(!landed(true, 0));
        assert!(landed(true, 1));
        assert!(!landed(false, 1));
    }

    /// The command band claims no action-SM pass, and the walk steps once a
    /// battle frame there all the same: at three vsyncs a pass a two-slot
    /// seed holds its stage `72` vsyncs (request, issue, the poll that finds
    /// `25.6` vsyncs of read done, and the applier behind it, a slot).
    #[test]
    fn a_turn_seed_walks_on_passes_in_the_command_band() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.set_battle_frame_step(3);
        while !w.clock.display_frames.is_multiple_of(3) {
            w.clock.display_frames += 1;
        }
        let seed = w.clock.display_frames;
        w.battle_ctx.menu_open = 1;
        w.casting.sideband_turn_passes = Some(
            legaia_engine_battle_loop::cast_fx_state::SidebandTurnPasses {
                slots_left: 2,
                request: seed,
                starts: [Some(seed), None],
                frame: Some(w.battle_frame_id()),
                ..Default::default()
            },
        );
        while w.battle_ctx.menu_open != 0 {
            w.clock.display_frames += 1;
            w.tick_sideband_token();
        }
        assert_eq!(w.clock.display_frames - seed, 72);
    }

    /// Ticks from a summon invoke's pass to the first pass that opens with
    /// the stage down, at `step` vsyncs a pass, and whether that tick opens
    /// one.
    fn summon_stage_ticks(step: u8) -> (u64, bool) {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.toggles.battle_sm_frame_cadence = true;
        w.toggles.battle_sideband_turn_passes = true;
        w.casting.sideband_first_seek_seat = Some(0);
        w.set_battle_frame_step(step);
        // A pass ahead of the invoke's, so the clock stands on its grid.
        while !w.battle_sm_pass_due() {
            w.clock.display_frames += 1;
        }
        let seed = w.clock.display_frames;
        w.battle_ctx.summon_frame_idx = 0xCF;
        w.battle_ctx.menu_open = 1;
        w.close_sideband_summon_pass();
        for _ in 0..400 {
            w.clock.display_frames += 1;
            let opens = w.battle_sm_pass_due();
            if w.battle_ctx.menu_open == 0 {
                return (w.clock.display_frames - seed, opens);
            }
            w.tick_sideband_token();
            w.close_sideband_summon_pass();
        }
        panic!("the stage never fell");
    }

    /// The summon seed's stage walks the applier's passes: a slot is one pass
    /// to request, one to issue, its `25.6`-vsync read and the applier's pass
    /// behind the poll that finds it. The `0x9D` recording's step-`1` passes
    /// hold a slot `28` vsyncs and the next request one more. The stage falls
    /// at a pass's end, so the next pass opens with it down.
    #[test]
    fn a_summon_seed_drops_its_stage_at_the_end_of_a_pass() {
        assert_eq!(summon_stage_ticks(1), (3 * 29 + 29, true));
        assert_eq!(summon_stage_ticks(2), (3 * 32 + 32, true));
    }
}

#[cfg(test)]
mod melee_inputs_tests;

#[cfg(test)]
mod impact_tint_arm_tests;

#[cfg(test)]
mod hp_delta_liveness_tests {
    use super::*;

    /// The two `hp == 0 -> liveness = 0` sites - the per-hit fold in
    /// [`World::apply_battle_hp_delta`] and the per-tick dead-marking sweep in
    /// [`World::step_battle_frame`] - must apply the SAME predicate: dead
    /// means `max_hp > 0 && hp == 0`. A seated-but-unrolled slot
    /// (`max_hp == 0`) taking a zero-damage hit is not a death on either
    /// path; a statted slot drained to zero is a death on both.
    #[test]
    fn zero_damage_on_an_unrolled_slot_is_not_a_death_on_either_path() {
        let mut w = World::new();
        w.enter_battle(1, 1);
        // Slot 0: seated but never statted (the hollow-party shape).
        w.actors[0].battle.hp = 0;
        w.actors[0].battle.max_hp = 0;
        w.actors[0].battle.liveness = 1;
        // Slot 1: a real combatant.
        w.actors[1].battle.hp = 40;
        w.actors[1].battle.max_hp = 500;
        w.actors[1].battle.liveness = 1;

        // Path 1: the per-hit fold. A 0-damage hit on the hollow slot lands
        // on `hp == 0` but must not mark it dead.
        assert_eq!(w.apply_battle_hp_delta(0, 0), 0);
        assert_eq!(
            w.actors[0].battle.liveness, 1,
            "apply_battle_hp_delta marked an unrolled slot dead"
        );

        // Path 2: the sweep predicate, same actor state, same verdict.
        let swept_dead = w.actors[0].battle.max_hp > 0 && w.actors[0].battle.hp == 0;
        assert!(!swept_dead, "the sweep and the fold must agree");

        // And the real death still resolves on both: drain the statted slot.
        assert_eq!(w.apply_battle_hp_delta(1, 40), 40);
        assert_eq!(w.actors[1].battle.hp, 0);
        assert_eq!(
            w.actors[1].battle.liveness, 0,
            "a statted slot at zero HP is dead on the fold path"
        );
        assert!(w.actors[1].battle.max_hp > 0 && w.actors[1].battle.hp == 0);
    }
}

/// The caster's `+0x1F5` as the summon band's `0x33` reads it: the effect-script
/// cursor of the committed invoke clip (`Actor::battle_effect_cursor`, which the
/// walker `FUN_801DEA50` bumps per fired record and the anim commit
/// `FUN_8004AD80` zeroes). Before the invoke clip commits the byte is still
/// the previous clip's zeroed cursor, so the band waits. A caster with no
/// effect script, or whose invoke clip carries no record to fire, cannot
/// raise it and is cued at once (the port's clip-less stand-in).
// REF: FUN_801DEA50 (`0x801DEC08..0x801DEC48`), FUN_8004AD80
fn summon_windup_cue(a: &Actor) -> u8 {
    use legaia_engine_effects::action_effect_script::EffectRecord;
    let Some(script) = a.battle_effect_script.as_ref() else {
        return 1;
    };
    if a.battle.queued_anim != a.battle.current_anim {
        return 0;
    }
    let first_fires = EffectRecord::at(script, 0).is_some_and(|r| r.frame != 0);
    if first_fires {
        a.battle_effect_cursor
    } else {
        1
    }
}

impl World {
    /// Fold the battle events queued since `events_before` - the tick's own
    /// tail - and re-publish them for the hosts to observe. Each event is
    /// folded once (see [`Self::live_battle_tick`]).
    pub(in crate::world) fn fold_new_battle_events(&mut self, events_before: usize) {
        let events: Vec<BattleEvent> = self.pending_battle_events.split_off(events_before);
        for e in &events {
            if let BattleEvent::ApplyArtStrike {
                actor_slot,
                target_slot,
                outcome,
                ..
            } = e
            {
                // Surface the resolved strike damage for HUD popups (the
                // fold below applies the HP side; this is cosmetic only).
                if let Some(dmg) = outcome.damage
                    && dmg > 0
                {
                    self.battle.hit_fx.push(BattleHitFx {
                        target_slot: *target_slot,
                        amount: dmg,
                        is_heal: false,
                        is_crit: false,
                        numeral_only: false,
                    });
                }
                // A connecting art strike arms the impact-tint triple on
                // its target from the acting record's `+0x7A` class - the
                // same `FUN_801EC3E4` arm the basic swing takes (retail
                // runs that routine once per strike; a zero-damage connect
                // still reaches it).
                // REF: FUN_801EC3E4
                if outcome.damage.is_some() {
                    let class = self.attacker_impact_class(usize::from(*actor_slot));
                    if class < legaia_engine_battle::move_power::IMPACT_CLASS_LIMIT {
                        self.arm_impact_tint(usize::from(*target_slot), class);
                    }
                }
            }
            self.fold_battle_event(e);
        }
        // Re-publish the folded stream so hosts can still *observe* it. The
        // loop owns the gameplay fold (folding twice would apply an art
        // strike's HP twice), but the same stream also carries
        // presentation-only members - `CameraFrameHeight`, anim / cast
        // triggers - and taking it here used to drop those on the floor for
        // every host running the live loop. Hosts drain, they do not fold.
        // Appended, not prepended: an undrained backlog keeps its order and
        // this tick's tail stays behind it.
        self.pending_battle_events.extend(events);
    }
}

#[cfg(test)]
mod passive_sweep_tests {
    use super::*;
    use legaia_engine_battle_vm::status_effects::StatusKind;

    fn guarded_world(word0: u32, word1: u32) -> World {
        let mut w = World::new();
        w.load_party(legaia_save::Party::zeroed(3));
        w.enter_battle(3, 2);
        w.party.party_count = 3;
        let mut bits = [0u8; legaia_save::ABILITY_BITS_LEN];
        bits[0..4].copy_from_slice(&word0.to_le_bytes());
        bits[4..8].copy_from_slice(&word1.to_le_bytes());
        w.party.roster.members[0].set_ability_bits(bits);
        for a in w.actors.iter_mut().take(3) {
            a.battle.hp = 100;
            a.battle.liveness = 100;
        }
        w
    }

    /// A Venom a monster's swing landed on a Poison Guard 1 wearer goes on
    /// the sweep, raw or tracked; an unguarded member keeps hers.
    #[test]
    fn a_guard_clears_what_an_unguarded_applier_wrote() {
        let mut w = guarded_world(1 << 0x16, 0);
        w.battle.status_effects.apply(0, StatusKind::Venom);
        w.actors[0].battle.field_flags = 0x0802;
        w.battle.status_effects.apply(1, StatusKind::Venom);
        w.tick_battle_passive_sweep();
        assert!(!w.battle.status_effects.has(0, StatusKind::Venom));
        assert_eq!(w.raw_status_word(0), 0x0802, "only Venom is guarded");
        assert!(w.battle.status_effects.has(1, StatusKind::Venom));
    }

    /// Maximum AP pins a living wearer's gauge at 100 and leaves a fallen
    /// one's alone.
    #[test]
    fn maximum_ap_pins_a_living_wearers_gauge() {
        let mut w = guarded_world(0, 0x400);
        w.actors[0].battle.spirit_gauge = 12;
        w.tick_battle_passive_sweep();
        assert_eq!(w.actors[0].battle.spirit_gauge, 100);
        w.actors[0].battle.spirit_gauge = 12;
        w.actors[0].battle.hp = 0;
        w.tick_battle_passive_sweep();
        assert_eq!(w.actors[0].battle.spirit_gauge, 12);
    }
}

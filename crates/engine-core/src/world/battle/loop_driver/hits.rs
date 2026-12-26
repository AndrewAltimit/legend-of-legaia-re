//! Battle hit resolution: the per-frame hit-event tick, hit apply modes and
//! power runs, zero-length clip hits, the melee landing, reaction, block roll
//! and juggle window, combo totals and the melee impact cue.

use super::*;
use crate::world::actors::battle_anim::NodeWalkGates;

/// Character-record `+0xF8` bit `0x1000`: accessory passive `0x2C` Arts
/// Power (War Soul), which lifts an Art hit's `13/10` to `14/10`
/// (`0x801ED0F8..0x801ED104`).
pub(in crate::world) const ABILITY_F8_ARTS_POWER: u32 = 0x1000;

/// Character-record `+0xF8` bit `0x200000`: accessory passive `0x35` Safe
/// Escape, the `lui a2,0x20` mask of the melee kernel's fleeing-defender
/// fold (`0x801ECFF4`).
pub(in crate::world) const ABILITY_F8_SAFE_ESCAPE: u32 = 0x0020_0000;

/// What the melee kernel's block gates decided for one hit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct MeleeBlock {
    /// The defender's block entry when the hit is blocked (retail's `s7`).
    pub entry: Option<u8>,
    /// The roll itself granted a block (`sltu s0,s1` at `0x801EC878`), which
    /// spends the approach terms even if the verdict is later overturned.
    pub roll_granted: bool,
    /// A party attacker's ability bit `0x4000` turned the block into a hit
    /// (`0x801ECB44..0x801ECB5C`, the stack flag at `0x20(sp)`).
    pub broken: bool,
    /// The Mystic Shield's arm fired, which clears the reaction either way
    /// (`_clear s7` at `0x801EEBD4`) and turns the defender.
    pub mystic: bool,
}

/// Display frames a timed strike-deal word reaches either side of its
/// recorded vsync ([`World::dealt_hit_word`]).
const DEALT_HIT_SLACK: u64 = 12;

/// The apply decision of one melee hit, for each outcome of its block roll
/// ([`World::melee_hit_plan`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeleeApply {
    /// The hit lands: the combo total lands on it.
    pub landed: bool,
    /// The hit is blocked: the combo total lands on it all the same.
    pub blocked: bool,
}

impl MeleeApply {
    /// One decision for either outcome.
    pub fn both(apply: bool) -> Self {
        Self {
            landed: apply,
            blocked: apply,
        }
    }
}

/// The action states whose blocked hits skip the apply look-ahead
/// (`ctx[+0x07] - 0x6E < 10`, `0x801EE710..0x801EE718`).
const BLOCK_LOOKAHEAD_SKIP_FIRST: u8 = 0x6E;
const BLOCK_LOOKAHEAD_SKIP_LAST: u8 = 0x77;

impl World {
    /// The engine seat of retail's per-frame damage-kernel call. For every
    /// actor whose committed one-shot clip is in flight, ask the kernel's
    /// head ([`vm::battle_action::hit_event_admits`]) whether the frame the
    /// clip is on is one of its `+0x10..+0x13` beats; resolve the hit; then
    /// run the tick's **event-path commit** - with a byte staged behind the
    /// clip (`ADVANCE_DONE`, retail `+0x1DC` bit 1) and the entry's `+0x76`
    /// lock clear, the queued clip commits once the cursor is past the beat
    /// by more than two frames ([`vm::battle_action::event_commit_due`]),
    /// cutting the swing short. That cut is the swing chain's pacing: a
    /// retail two-arrow attack starts its second swing three frames after
    /// the first one's hit, not at the first clip's end. Locked entries
    /// (every art record on the disc carries `+0x76 = 1`) play to their
    /// natural end and the next byte commits there
    /// ([`Self::tick_battle_animations`]).
    ///
    /// PORT: FUN_80047430 (`0x8004787C..0x800478A4`: the per-frame
    /// `FUN_801EC3E4(actor, entry, cursor >> 4)` call; `0x80047900..
    /// 0x80047A44`: the bit-1 event-path commit)
    /// REF: FUN_801EC3E4 (head guard chain ported as
    /// `legaia_engine_battle_vm::battle_action::hit_event_admits`)
    /// The `rand()` word a capture's strike deal holds for the hit landing
    /// now ([`BattleState::capture_hit_rand`]). An untimed word goes to the
    /// next hit. A timed one goes to the hit within [`DEALT_HIT_SLACK`]
    /// display frames of its vsync: retail's recording reads a word only off
    /// a hit whose spark burst shows in the draw count, so a blocked or
    /// missed swing leaves no word, and handed out in order the words fell
    /// on the wrong hits (`battle_rugi_caruban_3_strike`: Flap's two events
    /// took the words retail's Bite and last swing drew). A word whose
    /// window has passed is dropped; a hit with no word in reach draws on
    /// the world stream.
    fn dealt_hit_word(&mut self) -> Option<u32> {
        let now = self.clock.display_frames;
        let q = &mut self.battle.capture_hit_rand;
        while let Some(&(_, Some(at))) = q.front() {
            if at + DEALT_HIT_SLACK < now {
                q.pop_front();
            } else {
                break;
            }
        }
        match q.front().copied() {
            Some((w, None)) => {
                q.pop_front();
                Some(w)
            }
            Some((w, Some(at))) if at <= now + DEALT_HIT_SLACK => {
                q.pop_front();
                Some(w)
            }
            _ => None,
        }
    }

    /// The combo readout's fold into the acting member's Max Damage and Max
    /// Hits words (`FUN_801E805C`, `0x801E88D4..0x801E89D8`), run each battle
    /// frame after the hits: the readout pass is the action SM's prologue,
    /// and a running maximum reads the same a frame either side.
    ///
    /// REF: FUN_801E805C (kernel `battle_value_readout::fold_combo_records`)
    pub(in crate::world) fn fold_combo_records(&mut self) {
        let ctx = &self.battle_ctx;
        if !ctx.combo_readout_up {
            return;
        }
        let acting = ctx.active_actor;
        let party = self.party.party_count;
        let Some(category) = self
            .actors
            .get(usize::from(acting))
            .map(|a| a.battle.action_category)
        else {
            return;
        };
        // An engine slot past the party is a monster seat: retail's `>= 3`.
        let seat = if acting < party { acting } else { 3 };
        let (total, pushes) = (ctx.combo_total, ctx.readout_pushes);
        let rslot = self.party_roster_slot(usize::from(acting));
        let Some(rec) = self.party.roster.members.get_mut(rslot) else {
            return;
        };
        let mut r = rec.battle_records();
        let (d, h) = legaia_engine_battle_vm::battle_value_readout::fold_combo_records(
            true,
            seat,
            category,
            total,
            pushes,
            (r.max_damage, r.max_hits),
        );
        if (d, h) != (r.max_damage, r.max_hits) {
            r.max_damage = d;
            r.max_hits = h;
            rec.set_battle_records(r);
        }
    }

    pub(in crate::world) fn tick_battle_hit_events(&mut self) {
        self.begin_battle_hit_pass();
        for i in 0..self.actors.len() {
            self.tick_battle_hit_events_seat(i, None);
        }
    }

    /// The pass-wide head of [`Self::tick_battle_hit_events`]: a fresh
    /// action starts a fresh combo total on every target, and the pass's
    /// post-commit re-walk list starts empty.
    pub(in crate::world) fn begin_battle_hit_pass(&mut self) {
        use legaia_engine_battle_vm::battle_action::ActionState;
        if self.battle_ctx.action_state == ActionState::Begin.as_byte() {
            for a in self.actors.iter_mut() {
                a.battle.damage_accum = 0;
            }
            // The absorb puff's cue latch `0x801F698C`, cleared by the same
            // Begin arm (`sw zero` at `0x801E2CB0`).
            self.battle.absorb_cue_latch = false;
        }
        self.battle.hit_commit_rewalk.clear();
    }

    /// Actor `i`'s hit walk and event-path commit, as its own anim tick runs
    /// them, and the re-walk bookkeeping of the commits it lands.
    ///
    /// Returns every seat's commit count from just before the walk's first
    /// step able to commit, or `None` when the walk took no such step and so
    /// landed no commit, which is nearly every seat on nearly every tick.
    pub(in crate::world) fn tick_battle_hit_events_seat(
        &mut self,
        i: usize,
        outgoing: Option<(i16, NodeWalkGates)>,
    ) -> Option<Vec<u32>> {
        let commits_before = self.tick_battle_hit_events_for(i, outgoing)?;
        // Retail runs this walk inside actor `i`'s own anim tick, so a
        // commit it lands on `i` itself or on a seat whose tick comes
        // later in the pass is that seat's own-tick commit - walked
        // again at the new clip's first frame (`0x80047BC4..0x80047C38`).
        // One landed on an earlier seat waits for that seat's next tick.
        for (k, &before) in commits_before.iter().enumerate() {
            if k >= i
                && self.actors.get(k).map(|a| a.battle_clip_commits) != Some(before)
                && !self.battle.hit_commit_rewalk.contains(&k)
            {
                self.battle.hit_commit_rewalk.push(k);
            }
        }
        Some(commits_before)
    }

    /// Every seat's commit count, read ahead of a step that may commit.
    fn battle_clip_commit_counts(&self) -> Vec<u32> {
        self.actors.iter().map(|a| a.battle_clip_commits).collect()
    }

    /// One actor's slice of [`Self::tick_battle_hit_events`]: the hit walk
    /// of actor `i`'s committed clip and its event-path commit. Only
    /// [`Self::resolve_hit_event`] and the boundary commit can land a clip
    /// commit, so the seats' counts are read ahead of the first of them.
    ///
    /// `outgoing` carries the clip's walk frame when its effect and cue walks
    /// are still owed: retail makes them between the hit walk and the cut
    /// (`0x800478B8` / `0x800478E4` ahead of `0x80047A3C`), so a record or cue
    /// due on the cut's own pass fires on the clip that authored it
    /// (`kor_approach_m165_07070909`: clip `7`'s third cue on frame `11`, cut
    /// at frame `12`).
    // PORT: FUN_80047430 (`0x800478A8..0x800478E8` ahead of the cut at `0x80047A3C`)
    fn tick_battle_hit_events_for(
        &mut self,
        i: usize,
        outgoing: Option<(i16, NodeWalkGates)>,
    ) -> Option<Vec<u32>> {
        use legaia_engine_battle_vm::battle_action::{
            ActorFlags, event_commit_due, hit_event_admits,
        };
        let state = self.battle_ctx.action_state;
        let (source, rewound) = {
            let a = &mut self.actors[i];
            match (a.battle_staged_anim, a.battle_animation.as_mut()) {
                (Some(_), Some(p)) => (
                    // On the crossing tick the walk reads the advanced
                    // cursor, as the anim tick hands it (`0x80047890..0x800478A4`).
                    p.hit_source()
                        .map(|src| (src, p.crossing_frame().unwrap_or(p.current_frame()))),
                    p.take_loop_rewound(),
                ),
                _ => (None, false),
            }
        };
        let (src, frame) = source?;
        // The loop-window arm's re-zero (`0x80047840..0x80047878`): on a
        // rewind, a party slot playing dynamic slot `0x11` under a latched
        // Hyper / Super constant restarts its hit index and effect cursor,
        // so the windowed clip re-fires its hits each cycle.
        // PORT: FUN_80047430 (`0x80047840..0x80047878`)
        if rewound && self.loop_rewind_rezeroes(i) {
            let a = &mut self.actors[i];
            {
                a.battle.input_cursor = 0;
                a.battle_effect_cursor = 0;
                a.battle_anim_cue_cursor = 0;
            }
        }
        let frame_u8 = frame.clamp(0, 255) as u8;
        let hit_index = self.actors[i].battle.input_cursor;
        let mut commits_before = None;
        if let Some(hit) = hit_event_admits(
            state,
            &src.power_run,
            &src.event_frames,
            hit_index,
            frame_u8,
        ) {
            commits_before = Some(self.battle_clip_commit_counts());
            self.resolve_hit_event(i as u8, hit, src.power_run, src.event_frames);
            // The epilogue bump (`lbu` / `addiu 1` / `sb` on `+0x1F4` at
            // `0x801EECDC..0x801EECE8`), on every resolved call and after the
            // body: the weapon fold's head reads the cursor the hit was
            // admitted on (`sltiu v0,v1,0x4` at `0x801EC480`), so a clip's
            // fourth hit folds as its first three do.
            let a = &mut self.actors[i].battle;
            a.input_cursor = a.input_cursor.wrapping_add(1);
        }
        // The event-path commit: only with a byte staged behind this clip.
        let staged_behind = self.actors[i]
            .battle
            .flag_bits
            .has(ActorFlags::ADVANCE_DONE);
        let four_slot = Self::committed_four_slot_beat(&self.actors[i]);
        if staged_behind && event_commit_due(&src.event_frames, four_slot, src.event_lock, frame) {
            if commits_before.is_none() {
                commits_before = Some(self.battle_clip_commit_counts());
            }
            if let Some((walk, gates)) = outgoing {
                if gates.hits_and_effects {
                    self.step_actor_effect_script(i, walk);
                }
                if gates.cues {
                    self.step_actor_anim_cues(i, walk);
                }
            }
            // The cut takes the entry's `+0x0E` displacement pro-rated by
            // how far the clip got - no HP test on this path, unlike the
            // natural end (`+0x228` taken as clear, as there).
            // PORT: FUN_80047430 (`0x80047950..0x80047A28`)
            let a = &mut self.actors[i];
            if let Some(p) = a.battle_animation.as_ref() {
                let step = p.end_root_step();
                if step != 0 {
                    let frames = p.frame_count().min(255) as u8;
                    let (sin, cos) = legaia_engine_system::trig::trig12(a.battle.facing_angle);
                    let (dx, dz) =
                        legaia_engine_battle_vm::battle_action::motion::event_cut_root_step(
                            sin, cos, step, frame, frames,
                        );
                    a.move_state.world_x = a.move_state.world_x.wrapping_add(dx as i16);
                    a.move_state.world_z = a.move_state.world_z.wrapping_add(dz as i16);
                }
            }
            self.commit_staged_battle_anim_at_boundary(i);
        }
        commits_before
    }

    /// Resolve one admitted hit event of `attacker`'s committed clip: the
    /// weapon fold, the melee roll with the clip's power byte, the
    /// accumulate, the art record's side data (status, hit cue) when the
    /// latched staged id names a Tactical Art, and the retail apply law -
    /// the hit landing once the band has left the strike loop (cursor parked
    /// at `0xFF`) that is its clip's last listed hit subtracts the whole
    /// accumulated total from live HP.
    ///
    /// PORT: FUN_801EC3E4 (`0x801EE984..0x801EEA40`: the apply gate -
    /// `ctx[+0x15] == 0xFF` and `entry[0x11 + idx] == 0 || idx == 3`)
    pub(super) fn resolve_hit_event(
        &mut self,
        attacker: u8,
        hit: legaia_engine_battle_vm::battle_action::HitEvent,
        power_run: [u8; 4],
        event_frames: [u8; 4],
    ) {
        use legaia_engine_battle_vm::battle_action::{fold_weapon_atk_on_hit, staged_art_constant};
        let state = self.battle_ctx.action_state;
        let (party, latched, chosen, committed) = {
            let a = &self.actors[attacker as usize];
            (
                a.battle_monster_id.is_none(),
                a.battle.latched_anim,
                a.battle.chosen_art,
                a.battle.current_anim,
            )
        };
        let art = staged_art_constant(latched, chosen, party);
        let Some(target) = self.resolve_attack_target(attacker) else {
            // Retail's kernel reads the target `+0x1DD` as it stands
            // (`lbu s4,0x1dd(v0)` at `0x801EC450`) and tests the limb miss
            // before anything reads its HP (`0x801EC488..0x801EC554`), so a
            // strike that goes on after its target fell still misses on its
            // class and raises the skip strobe: the cue cursor steps over
            // the impact cue. Vahn's third strike of a `343` chain on a
            // `rikuroa` monster the second one killed is silent in retail
            // (`captures/w53-E/films/absorb_trace`); the port, finding no
            // living target, returned before the miss and its walk sounded
            // the impact cue `0x08` on a body that was not there.
            let fallen = self
                .actors
                .get(attacker as usize)
                .map(|a| a.battle.active_target)
                .filter(|&t| {
                    self.actors
                        .get(usize::from(t))
                        .is_some_and(|x| x.battle_monster_id.is_some())
                });
            if let Some(t) = fallen
                && legaia_engine_battle_vm::battle_action::limb_misses(
                    party,
                    hit.power_byte,
                    self.attack_swing_class_of(t),
                )
            {
                self.battle_ctx.effect_skip_strobe = 1;
                self.consume_effect_skip_strobe(attacker as usize);
            }
            return;
        };
        let Some(apply) = self.melee_hit_plan(attacker, target, &hit, &power_run, &event_frames)
        else {
            self.battle_ctx.effect_skip_strobe = 1;
            self.consume_effect_skip_strobe(attacker as usize);
            log::debug!(
                "battle hit: slot {attacker} -> {target} hit {} pb {:#04x} MISS (class {})",
                hit.hit_index,
                hit.power_byte,
                self.attack_swing_class_of(target)
            );
            return;
        };
        // The execution-time equipment fold, through the port of the
        // resolver's own arms: a register value (`s0` from `0x801ECB84`) the
        // damage body rolls with, never stored back to `+0x158`.
        let fold = {
            let host = BattleHostImpl { world: self };
            fold_weapon_atk_on_hit(&host, attacker, state, &hit)
        };
        // The kill check's own gates (`0x801EE128..0x801EE1A4`) are the apply
        // gate's: mode `0xFF` skips it, a non-zero mode on a monster target
        // takes it, and otherwise it needs the parked cursor
        // (`ctx[+0x15] == 0xFF`, `0x801EE15C`) and the clip's last beat
        // (`entry[0x11 + idx] == 0 || idx == 3`, `0x801EE180..0x801EE19C`).
        let (dmg, applied) =
            self.land_melee_hit_folded(attacker, target, hit.power_byte, committed, apply, fold);
        if let Some(art) = art {
            self.apply_art_hit_side_data(attacker, target, art, hit.hit_index, dmg);
        }
        self.expansion_art_hit_rider(attacker, target, dmg);
        if applied {
            self.apply_combo_total(target);
        }
        let running_total = self.actors[target as usize].battle.damage_accum;
        log::debug!(
            "battle hit: slot {attacker} -> {target} hit {} pb {:#04x} dmg {dmg} total {running_total} applied {applied} (state {state:#04x}, cursor {:#04x}, committed {committed:#04x}, latched {latched:#04x})",
            hit.hit_index,
            hit.power_byte,
            self.actors[attacker as usize].battle.strike_index
        );
        self.battle
            .hit_events
            .push(legaia_engine_battle::battle_events::BattleHitEvent {
                attacker_slot: attacker,
                target_slot: target,
                hit_index: hit.hit_index,
                power_byte: hit.power_byte,
                damage: dmg,
                running_total: running_total.min(u32::from(u16::MAX)) as u16,
                applied,
                is_art: art.is_some(),
            });
    }

    /// What one admitted hit does ahead of its roll: `None` when it misses on
    /// the limb-vs-height law, else whether the combo total lands on this
    /// hit, for each outcome of the block roll.
    ///
    /// The limb-vs-height miss (`0x801EC488..0x801EC554`) comes ahead of the
    /// equipment fold, the block roll and every damage stage: a party hit
    /// whose power byte cannot reach the target's `+0x1E` class does nothing
    /// but raise the effect-skip strobe and take the epilogue's `+0x1F4`
    /// bump (already taken by the caller). No accumulate, no apply, no
    /// flinch, no hit event - the earlier hit's apply-mode look-ahead has
    /// already landed any total this one could strand.
    ///
    /// Retail's apply **mode** is computed after every admitted hit
    /// (`0x801EE060..0x801EE128`). The ordinary arm is the cursor-parked /
    /// last-beat pair (`ctx[+0x15] == 0xFF` and `entry[0x11 + idx] == 0 ||
    /// idx == 3`); the early arm lands the total now because nothing left in
    /// the action can connect with the target's size class; the carry arm
    /// lands nothing at all while the War God Icon's Attack x2 pair is still
    /// running. It reads the look-ahead and the cursor, never the hit's
    /// damage, so it is taken ahead of the roll: the kill check that sits
    /// between the two needs it.
    ///
    /// PORT: FUN_801EC3E4 (`0x801EC488..0x801EC554`, `0x801EE128..0x801EE1A4`,
    /// `0x801EE6D4..0x801EE720`, `0x801EE984..0x801EEA40`)
    pub(in crate::world) fn melee_hit_plan(
        &self,
        attacker: u8,
        target: u8,
        hit: &legaia_engine_battle_vm::battle_action::HitEvent,
        power_run: &[u8; 4],
        event_frames: &[u8; 4],
    ) -> Option<MeleeApply> {
        use legaia_engine_battle_vm::battle_action::{
            APPLY_MODE_CARRY, APPLY_MODE_EARLY, STRIKE_CURSOR_PARKED, limb_misses,
        };
        let party = self
            .actors
            .get(attacker as usize)
            .is_some_and(|a| a.battle_monster_id.is_none());
        if limb_misses(party, hit.power_byte, self.attack_swing_class_of(target)) {
            return None;
        }
        let cursor_parked = self
            .actors
            .get(attacker as usize)
            .is_some_and(|a| a.battle.strike_index == STRIKE_CURSOR_PARKED);
        let last_of_clip = hit.hit_index >= 3
            || event_frames
                .get(usize::from(hit.hit_index) + 1)
                .is_none_or(|&f| f == 0);
        let ordinary = cursor_parked && last_of_clip;
        let landed = match self.hit_apply_mode(attacker, target, power_run, hit.hit_index) {
            APPLY_MODE_CARRY => false,
            APPLY_MODE_EARLY => true,
            _ => ordinary,
        };
        // A blocked hit runs its own copy of the look-ahead
        // (`0x801EE6D4..0x801EE980`), which action states `0x6E..=0x77` skip
        // whole - War God arm included (`addiu v0,v0,-0x6e; sltiu v0,v0,0xa;
        // bne v0,zero,0x801EE984` at `0x801EE710..0x801EE718`, with `s2`
        // still `0`): there the ordinary pair alone decides.
        let blocked = if (BLOCK_LOOKAHEAD_SKIP_FIRST..=BLOCK_LOOKAHEAD_SKIP_LAST)
            .contains(&self.battle_ctx.action_state)
        {
            ordinary
        } else {
            landed
        };
        Some(MeleeApply { landed, blocked })
    }

    /// Consume the effect-record skip strobe `ctx[+0x263]` on `slot`: clear
    /// it and bump the actor's effect (`+0x1F5`) and cue (`+0x1F6`) cursors
    /// without walking a record - `FUN_801DEA50`'s `0x801DEBF4..0x801DEC48`
    /// arm. Retail's consumer is the effect-script call the anim tick makes
    /// for the same actor right after the kernel (`0x800478A0` ->
    /// `0x800478B8`); the engine walks the effect script earlier in the frame
    /// ([`Self::tick_battle_animations`]), so the strobe is consumed here, on
    /// the actor whose hit raised it, instead of on the next frame's first
    /// walk - which would be another seat's.
    ///
    /// PORT: FUN_801DEA50 (`0x801DEBF4..0x801DEC48`, the skip arm)
    pub(in crate::world) fn consume_effect_skip_strobe(&mut self, slot: usize) {
        if self.battle_ctx.effect_skip_strobe == 0 {
            return;
        }
        self.battle_ctx.effect_skip_strobe = 0;
        if let Some(a) = self.actors.get_mut(slot) {
            a.battle_effect_cursor = a.battle_effect_cursor.wrapping_add(1);
            a.battle_anim_cue_cursor = a.battle_anim_cue_cursor.wrapping_add(1);
        }
    }

    /// The apply mode of one admitted hit - retail's `s2`
    /// (`legaia_engine_battle_vm::battle_action::apply_mode`).
    ///
    /// The look-ahead it feeds walks the rest of this clip's power run and
    /// then every stream byte the strike cursor has not reached, resolving
    /// each byte's action entry through the same clip lookup the anim commit
    /// uses. `hit.hit_index + 1` is the index retail seeds from
    /// `actor[+0x1F4]`: the engine bumps that counter before resolving, so the
    /// two agree.
    ///
    /// PORT: FUN_801EC3E4 (`0x801EDEE4..0x801EE128`)
    pub(in crate::world) fn hit_apply_mode(
        &self,
        attacker: u8,
        target: u8,
        power_run: &[u8; 4],
        hit_index: u8,
    ) -> u8 {
        let Some(a) = self.actors.get(attacker as usize) else {
            return legaia_engine_battle_vm::battle_action::APPLY_MODE_NORMAL;
        };
        // A monster attacker keeps the ordinary arm: both copies test the
        // attacker's seat (`sltiu v1,s6,3` / `beq` to the `s2 = 0` exit at
        // `0x801EDECC..0x801EDED0` and `0x801EE730..0x801EE734`) before any
        // look-ahead.
        if a.battle_monster_id.is_some() {
            return legaia_engine_battle_vm::battle_action::APPLY_MODE_NORMAL;
        }
        // **Both** copies of the kernel gate on a monster target before they
        // compute anything: `sltiu v0,a0,0x3` on the target slot at
        // `0x801EDEB8` and `0x801EE724`, each branching past the look-ahead
        // *and* past the War God arm. Retail's literal is `3`; the port asks
        // for the seated party width. A party target therefore always takes
        // the ordinary arm - which is what makes the record-direct
        // `0x801C9348[target - 3]` read in the decision well-defined.
        if usize::from(target) < usize::from(self.party.party_count.clamp(1, 3)) {
            return legaia_engine_battle_vm::battle_action::APPLY_MODE_NORMAL;
        }
        let cursor = a.battle.strike_index;
        let queue = a.battle.params;
        let bits = legaia_engine_battle_vm::battle_action::remaining_hit_class_bits(
            power_run,
            hit_index.wrapping_add(1),
            &queue,
            cursor,
            |b| self.entry_power_run_for(attacker as usize, b),
        );
        // Retail reads the attacker's ability word `+0xF4` for the War God
        // Icon bit; a monster attacker has no character record, so the word
        // reads 0 and the carry arm cannot fire for it.
        let ability = if a.battle_monster_id.is_none() {
            self.party
                .character_ability_bits
                .get(attacker as usize)
                .copied()
                .unwrap_or(0)
        } else {
            0
        };
        legaia_engine_battle_vm::battle_action::apply_mode(
            bits,
            self.attack_swing_class_of(target),
            ability,
            self.battle_ctx.attack_x2_pass,
        )
    }

    /// The four power bytes of the action entry a stream byte names
    /// (retail `0x801C9360[slot][byte]` -> `entry[+0x00..+0x04]`), resolved
    /// through the same clip lookup [`Self::staged_byte_has_clip`] uses.
    pub(super) fn entry_power_run_for(&self, slot: usize, staged: u8) -> Option<[u8; 4]> {
        use vm::anim_vm::{StagedAnimTarget, resolve_staged_anim};
        let actor = self.actors.get(slot)?;
        let clip = match resolve_staged_anim(staged) {
            StagedAnimTarget::ArtBank { record, .. } if actor.battle_art_bank.is_some() => actor
                .battle_art_bank
                .as_ref()
                .and_then(|b| b.get(record as usize))
                .and_then(|c| c.as_ref()),
            _ => actor
                .battle_action_clips
                .as_ref()
                .and_then(|cl| cl.get(staged as usize))
                .and_then(|c| c.as_ref()),
        }?;
        clip.entry_power_run()
    }

    /// Whether the byte the chain just staged on `slot` has a clip with an
    /// entry head to play - the test that separates a real, paced clip
    /// from the zero-length fallback. Mirrors the anim commit's lookup
    /// ([`Self::commit_staged_battle_anim_at_boundary`]).
    pub(super) fn staged_byte_has_clip(&self, slot: usize, staged: u8) -> bool {
        use vm::anim_vm::{StagedAnimTarget, resolve_staged_anim};
        let Some(actor) = self.actors.get(slot) else {
            return false;
        };
        let clip = match resolve_staged_anim(staged) {
            StagedAnimTarget::ArtBank { record, .. } if actor.battle_art_bank.is_some() => actor
                .battle_art_bank
                .as_ref()
                .and_then(|b| b.get(record as usize))
                .and_then(|c| c.as_ref()),
            _ => actor
                .battle_action_clips
                .as_ref()
                .and_then(|cl| cl.get(staged as usize))
                .and_then(|c| c.as_ref()),
        };
        clip.is_some_and(|c| c.has_entry_head() && c.frame_count > 0 && c.part_count > 0)
    }

    /// The zero-length-clip fallback: resolve every hit the staged byte
    /// would have carried, now. A party art constant walks its record's
    /// power list (the embedded entry's power run is that list); any other
    /// byte is one hit with the byte itself as the power byte - the swing
    /// command's own tier, the pre-clip reading. When the byte is the
    /// action's last (the terminator is next) the combo total lands.
    pub(super) fn resolve_zero_length_clip_hits(&mut self, attacker: u8, staged: u8) {
        use legaia_engine_battle_vm::battle_action::staged_art_constant;
        let (party, chosen, next_is_end) = {
            let a = &self.actors[attacker as usize];
            (
                a.battle_monster_id.is_none(),
                a.battle.chosen_art,
                a.battle.read_param(0) == 0,
            )
        };
        let Some(target) = self.resolve_attack_target(attacker) else {
            return;
        };
        let art = staged_art_constant(staged, chosen, party);
        let mut hits: Vec<u8> = Vec::new();
        if let Some(art) = art {
            let character = self.actors[attacker as usize].battle.character;
            if let Some(rec) = self.tables.art_records.get(&(character, art)) {
                hits.extend(rec.power.iter().filter_map(|p| match p {
                    // Re-encode the decoded power byte for the kernel.
                    legaia_art::PowerByte::Damage(ap) => Some(power_byte_of(*ap)),
                    legaia_art::PowerByte::NoDamage => None,
                }));
            }
            hits.truncate(usize::from(
                legaia_engine_battle_vm::battle_action::HIT_EVENT_SLOTS,
            ));
        }
        // Any other byte is one hit with the byte itself as the power byte -
        // except the `0x19` / `0x1A` art starters, whose records carry no
        // event frame (a retail starter clip plays with `+0x10 = 0`, capture
        // and disc alike), and bytes outside the kernel's admitted band.
        if hits.is_empty()
            && (0x0C..=0x1F).contains(&staged)
            && !legaia_art::ActionConstant::from_byte(staged).is_some_and(|a| a.is_starter())
        {
            hits.push(staged);
        }
        if hits.is_empty() {
            return;
        }
        let n = hits.len();
        for (i, power) in hits.into_iter().enumerate() {
            let applied = next_is_end && i + 1 == n;
            // The limb-vs-height miss gate (`vm::battle_action::limb_misses`)
            // holds here too. Retail's apply-mode look-ahead lands a total
            // early when nothing after it connects; the fallback has no
            // look-ahead, so a missed last hit lands what is already there.
            if legaia_engine_battle_vm::battle_action::limb_misses(
                party,
                power,
                self.attack_swing_class_of(target),
            ) {
                if applied {
                    self.apply_combo_total(target);
                }
                continue;
            }
            let dmg = self.land_melee_hit(attacker, target, power, staged, art.is_some(), applied);
            if let Some(art) = art {
                self.apply_art_hit_side_data(attacker, target, art, i as u8, dmg);
            }
            if applied {
                self.apply_combo_total(target);
            }
            let running_total = self.actors[target as usize].battle.damage_accum;
            self.battle
                .hit_events
                .push(legaia_engine_battle::battle_events::BattleHitEvent {
                    attacker_slot: attacker,
                    target_slot: target,
                    hit_index: i as u8,
                    power_byte: power,
                    damage: dmg,
                    running_total: running_total.min(u32::from(u16::MAX)) as u16,
                    applied,
                    is_art: art.is_some(),
                });
        }
    }

    /// The art record's per-hit side data retail's kernel does not carry
    /// (it reads the clip entry only): the status effect on a landing hit
    /// and the hit cue at this index, scheduled now (the clip is on the
    /// beat).
    pub(super) fn apply_art_hit_side_data(
        &mut self,
        attacker: u8,
        target: u8,
        art: legaia_art::ActionConstant,
        hit_index: u8,
        dmg: u16,
    ) {
        let character = self.actors[attacker as usize].battle.character;
        let Some(rec) = self.tables.art_records.get(&(character, art)) else {
            return;
        };
        let effect = rec.enemy_effect;
        let cue = rec.hit_cues.get(usize::from(hit_index)).copied();
        if dmg > 0
            && effect != legaia_art::EnemyEffect::None
            && self.actors[target as usize].battle.liveness != 0
        {
            let applied = self
                .battle
                .status_effects
                .apply_from_enemy_effect(target, effect);
            // Rot's applier rolls the disabled limb (`rand % 3`, the retail
            // `1 << (rand%3 + 3)` bit pick).
            if applied == Some(legaia_engine_battle_vm::status_effects::StatusKind::Rot) {
                let limb = (self.next_rand() % 3) as u8;
                self.battle.status_effects.set_rot_limb(target, limb);
            }
        }
        if let Some(cue) = cue
            && cue.is_sound()
        {
            self.audio
                .battle_sfx_cues
                .push(legaia_engine_battle::battle_events::BattleSfxCue {
                    kind: cue.kind,
                    timing_frames: 0,
                    actor_slot: attacker,
                    target_slot: target,
                });
        }
    }

    /// Roll one melee hit from `attacker` on `target` and **accumulate** it:
    /// the retail melee kernel `FUN_801EC3E4`'s body. Attacker ATK (plus the
    /// execution-time equipment fold of the committed command) is rolled
    /// against the defender's UDF / LDF with the underdog rewrite and the
    /// finisher's post stages; then the hit's damage goes into the target's
    /// combo accumulator (`target[+0x0]`, `0x801EDB40`) and HP-bar
    /// accumulator (`+0x10`, `0x801EDB58`), followed by the Spirit accrual,
    /// the popup, the impact cue and the flinch. Live HP is **not** touched;
    /// [`Self::apply_combo_total`] does that once per combo. Returns the
    /// damage the hit rolled.
    ///
    /// `power_byte` is the byte the kernel resolves the hit from - the clip
    /// entry's `entry[hit_index]` (`0x801EC494`): it picks the defence half
    /// (`(byte - 0x0C) % 10 < 5` -> UDF, [`vm::battle_formulas::physical_defense_is_udf`])
    /// and the power scalar (`0x801F64EC[(byte - 0x0C) % 5]`,
    /// [`vm::battle_formulas::command_power_scalar`]). A swing entry's byte 0
    /// is a real power byte (Vahn's high swing reads `0x18`, his low swing
    /// `0x1D`), not the command. `committed` is the attacker's `+0x1D9`
    /// (the committed anim id): the equipment fold dispatches on it and the
    /// art scale (`> 0x10`) reads it.
    ///
    /// **A melee swing always connects.** The routine contains no read of the
    /// accuracy / evasion halfword `+0x168` at all. `FUN_800402F4`'s
    /// selector-9 roll, which the port used to gate this strike on, is the
    /// **queued-action interrupt** check - a stun, not a miss. Retail's
    /// "Miss" on a normal attack is the limb-vs-height mismatch (`+0x1E`
    /// class 2 / 3 against the power byte's class, `0x801EC488..0x801EC554`,
    /// [`vm::battle_action::limb_misses`]), which the callers test before
    /// they get here.
    ///
    /// PORT: FUN_801EC3E4 (the accumulating body; the head is
    /// `legaia_engine_battle_vm::battle_action::hit_event_admits`)
    /// REF: FUN_800402F4 (selector 9 = the action-interrupt roll, ported as
    /// `battle_formulas::accuracy_roll`)
    pub fn land_melee_hit(
        &mut self,
        attacker: u8,
        target: u8,
        power_byte: u8,
        committed: u8,
        _is_art: bool,
        kill_check: bool,
    ) -> u16 {
        let fold = self.melee_equipment_fold(attacker, committed);
        self.land_melee_hit_folded(
            attacker,
            target,
            power_byte,
            committed,
            MeleeApply::both(kill_check),
            fold,
        )
        .0
    }

    /// The execution-time equipment fold for a strike that reaches
    /// [`Self::land_melee_hit`] without an admitted hit event (the
    /// zero-length-clip fallback, the plain round): half of the one
    /// equipment slot the committed command reads (`FUN_801EC3E4`'s
    /// `PTR_801CF4B4` arms - footwear for High / Low, slot 2 / 3 for the two
    /// arm commands, all five for an art). `committed` may be a queue byte
    /// here rather than the anim commit's slot number, so an art id maps onto
    /// the art arm the commit would have rewritten it to. Party attackers
    /// only; the monster branch performs no fold.
    pub(in crate::world) fn melee_equipment_fold(
        &self,
        attacker: u8,
        committed: u8,
    ) -> Option<u16> {
        if attacker >= self.party.party_count {
            return None;
        }
        let bonuses = self.battle.equip_atk.get(attacker as usize)?;
        let fold_command =
            if committed > legaia_engine_battle_vm::battle_formulas::ART_ANIM_THRESHOLD {
                legaia_engine_battle_vm::battle_formulas::ARMS_ART_COMMAND
            } else {
                committed
            };
        legaia_engine_battle_vm::battle_formulas::arms_weapon_atk_fold(fold_command, bonuses)
    }

    /// [`Self::land_melee_hit`] with the equipment fold already resolved:
    /// `fold` is what the resolver's arm adds to the base ATK in `s0`
    /// (`0x801ECB84`), `None` when no arm folds. `apply` holds the apply
    /// decision for each outcome of the block roll; the second value
    /// returned is the one that held.
    pub(in crate::world) fn land_melee_hit_folded(
        &mut self,
        attacker: u8,
        target: u8,
        power_byte: u8,
        committed: u8,
        apply: MeleeApply,
        fold: Option<u16>,
    ) -> (u16, bool) {
        let kill_check = apply.landed;
        let attacker_i = attacker as usize;
        let target_i = target as usize;
        // Base ATK (`+0x158`, seeded without equipment) plus the
        // execution-time equipment fold.
        let mut attack = self.battle.attack.get(attacker_i).copied().unwrap_or(0);
        if let Some(fold) = fold {
            attack = attack.saturating_add(fold);
        }
        // The block roll runs ahead of the damage rolls (`0x801EC5A8..
        // 0x801EC878` before the `0x801ECB84` fold), and a blocked hit skips
        // the whole damage body: `bne s7,zero,0x801EE6D4` at `0x801ECB60`.
        // The juggle counter is rewritten on every resolved hit, blocked or
        // not (`0x801ECA20..0x801ECA80`, after the block roll and ahead of
        // the `0x801ECB60` skip). It draws nothing.
        self.battle.juggle = self.next_juggle(target);
        let dealt = self.dealt_hit_word();
        // `LEGAIA_DIAG_DAMAGE`: the word a strike deal handed this hit, if
        // any, beside the one the world stream held.
        if std::env::var_os("LEGAIA_DIAG_DAMAGE").is_some() {
            let t = &self.actors[target_i];
            eprintln!(
                "dealt: {dealt:?} at {} own {} juggle {} defender clip {:#x} frame {} rate {} window {}",
                self.clock.display_frames,
                self.rng_state,
                self.battle.juggle,
                t.battle.current_anim,
                t.battle_animation
                    .as_ref()
                    .map_or(-1, |p| i32::from(p.current_frame())),
                t.battle.anim_rate.get(),
                t.battle_juggle_window,
            );
        }
        if let Some(word) = dealt {
            self.rng_state = word;
        }
        // A capture's seed names this hit as one retail's string landed, and the
        // block roll's word is the replay's, not retail's.
        let seeded_landing = self
            .battle
            .forced_melee_total
            .is_some_and(|(s, _)| s == target)
            && self
                .battle
                .forced_melee_hits
                .front()
                .is_some_and(|&(s, _)| s == target);
        let block = if seeded_landing {
            MeleeBlock::default()
        } else {
            self.roll_block(attacker, target, power_byte)
        };
        // A block the roll granted spends the approach terms on the spot
        // (`0x801EC888`), so a verdict the juggle window or the block breaker
        // then overturns rolls its damage without them. Otherwise the damage
        // roll below reads the two terms as they stand (`lh 0x6d2` at
        // `0x801ECED8`, `lh 0x6d4` at `0x801ED1E0`) and the hit path spends
        // them after it (`0x801EE3C4`). A block the juggle window forced
        // (`0x801EC974`) spends nothing.
        if block.roll_granted {
            self.battle.attack_ramp = 0;
            self.battle.guard_ramp = 0;
        }
        let (attack_ramp, guard_ramp) = (self.battle.attack_ramp, self.battle.guard_ramp);
        if block.entry.is_none() {
            self.battle.attack_ramp = 0;
            self.battle.guard_ramp = 0;
        }
        if let Some(block_entry) = block.entry {
            // `0x801EE6D4..0x801EE6F8`: the attacker's anim cue cursor steps
            // over one cue - the impact sound a landed hit would have made.
            if let Some(a) = self.actors.get_mut(attacker_i) {
                a.battle_anim_cue_cursor = (a.battle_anim_cue_cursor + 1)
                    .min(legaia_engine_battle::anim_cue::ANIM_CUE_TRACK_LEN);
            }
            // The sound tail is reached through the apply arm only, and the
            // grunt compares the committed pose against `+0x1F3`.
            let kill_check = apply.blocked;
            self.fire_melee_impact_cue(attacker, target, kill_check.then_some(block_entry));
            if block.mystic {
                self.mystic_tail(target_i, attacker_i);
            } else {
                // `0x801EEC30..0x801EEC6C`: the defender commits its block entry.
                self.commit_melee_reaction(target_i, attacker_i, block_entry);
            }
            return (0, kill_check);
        }
        if attacker < self.party.party_count {
            self.battle.party_melee_pushes = self.battle.party_melee_pushes.wrapping_add(1);
        }
        // The ring push itself (`0x801EDDD8..0x801EDDE4`), whoever swings.
        self.battle_ctx.readout_pushes = self.battle_ctx.readout_pushes.wrapping_add(1);
        let defense = self.battle.physical_defense_of(target, power_byte);
        // Spirit guard stance on the defender (a party slot that picked
        // Spirit and hasn't started its next turn).
        let target_guarding = self.battle.guarding.get(target_i).copied().unwrap_or(false)
            || self.safe_escape_guards(target);
        let hp = self
            .actors
            .get(attacker_i)
            .map(|a| a.battle.hp)
            .unwrap_or_default();
        let hit_inputs = legaia_engine_battle_vm::battle_formulas::PhysicalHit {
            attacker_atk: attack,
            attacker_hp: hp,
            defender_def: defense,
            command_scalar: legaia_engine_battle_vm::battle_formulas::command_power_scalar(
                power_byte,
            ),
            staged_anim: committed,
            // `0x801ED0F8..0x801ED104`: War Soul (record `+0xF8 & 0x1000`)
            // is read for a party attacker only.
            art_power_bit: attacker < self.party.party_count
                && self.party_ability_word_f8(attacker_i) & ABILITY_F8_ARTS_POWER != 0,
            affinity_pct: self.melee_affinity_pct(attacker, target),
            attacker_status: self.raw_status_word(attacker),
            defender_status: self.raw_status_word(target),
            defender_guarding: target_guarding,
            combo_scale: self.battle.juggle,
            attack_ramp,
            guard_ramp,
        };
        // The roll's two sides: retail's guard ladder runs on their
        // difference before the `Defense + 9999` cap (`0x801EDA00`).
        let seed = self.rng_state;
        let (rolled_raw, guard) =
            legaia_engine_battle_vm::battle_formulas::physical_rolls(&hit_inputs, &mut || {
                self.next_rand() as u16
            });
        // `LEGAIA_DIAG_DAMAGE`: the roll's inputs and its two sides, the
        // engine half of a `--hit-trace` recording's `damage.csv`.
        if std::env::var_os("LEGAIA_DIAG_DAMAGE").is_some() {
            eprintln!(
                "damage: att {attacker} tgt {target} seed {seed} atk {} def {} power {power_byte:#x} juggle {} ramps {}/{} ahp {} clip {committed:#x} affinity {} war_soul {} guarding {} -> raw {rolled_raw} guard {guard}",
                hit_inputs.attacker_atk,
                hit_inputs.defender_def,
                hit_inputs.combo_scale,
                hit_inputs.attack_ramp,
                hit_inputs.guard_ramp,
                hit_inputs.attacker_hp,
                hit_inputs.affinity_pct,
                hit_inputs.art_power_bit,
                hit_inputs.defender_guarding,
            );
        }
        let excess = rolled_raw.saturating_sub(guard);
        let mut raw = if self.toggles.use_damage_finish {
            // The melee kernel's inlined ladder (`0x801ED5CC..0x801EDA00`)
            // runs for a party defender struck by a monster seat
            // (`sltiu v0,v1,0x3` / `sltiu v0,a1,0x3` at `0x801ED5CC` /
            // `0x801ED5D8`) and keys every arm on the **attacking monster's
            // record element**, read record-direct (`lbu v1,0x1d(v0)` off
            // `0x801C9348[attacker - 3]`, e.g. `0x801ED640`, `0x801ED9E0`):
            // an Earth Jewel halves an earth monster's swing, and All Guard
            // takes its `3/4` unless that element is `7`. A party attacker
            // never reaches the ladder. Unlike the shared finisher it has no
            // no-damage floor, no Mystic Shield halve and no guard halve: the
            // Spirit stance is the roll's own triple.
            let ladder = (attacker >= self.party.party_count && target < self.party.party_count)
                .then(|| {
                    (
                        self.monster_seat_element(attacker_i).unwrap_or(7),
                        self.defender_resist(target),
                    )
                });
            legaia_engine_battle_vm::battle_formulas::melee_guard_ladder(excess, ladder)
        } else {
            excess.min(legaia_engine_battle_vm::battle_formulas::PHYSICAL_DAMAGE_CAP)
        } as u16;
        if attacker < self.party.party_count {
            let clip = self.actors[attacker_i].battle.current_anim;
            raw = self.forced_melee_amount(target, clip, raw, kill_check);
            // An expansion pack art's damage percent and element.
            raw = self.expansion_scale_art_hit(attacker, target, raw);
            raw = self.run_scale_art_hit(committed, raw);
        }
        // A Stoned defender takes nothing from this routine: `0x801EDA34`
        // jumps from the status test straight to `0x801EDD5C`, past the
        // on-hit strip, the combo and bar accumulators, the Spirit accrual
        // and the rumble.
        let stoned = self.raw_status_word(target)
            & legaia_engine_battle_vm::status_effects::display_flags::STONE
            != 0;
        // The block breaker's hit lands a quarter of the excess
        // (`srl v0,v0,0x2` at `0x801EDA54`).
        // PORT: FUN_801EC3E4 (`0x801EDA44..0x801EDA58`, the broken block's quarter)
        let mut dmg = if stoned {
            0
        } else if block.broken {
            raw >> 2
        } else {
            raw
        };
        if !stoned {
            // The kernel's on-hit strip: a target that is not Stone loses the
            // wakes-when-hit family `0x0F80` of its status word on every hit
            // (`andi v0,a1,0xf07f` / `sh v0,0x16e(a2)` at `0x801EDA5C`).
            // Numb `0x400` among them: a member marked by a missed Kiss of
            // Death wakes when struck, and is no longer passed over as inert
            // by the anim tick (`0x80047640`) when its turn comes up.
            // PORT: FUN_801EC3E4 (`0x801EDA28..0x801EDA60`, the on-hit strip)
            if let Some(t) = self.actors.get_mut(target_i) {
                t.battle.field_flags &=
                    !legaia_engine_battle_vm::status_effects::display_flags::DAMAGE_CLEARS;
            }
            self.battle.status_effects.on_damaged(target);
            dmg = self.melee_drain(attacker, guard, dmg);
            // Spirit runs on the hit after the quarter and the drain.
            self.accrue_melee_spirit_gauge(target, dmg);
        }
        // Accumulate: the combo total and the bar's owed delta, never live HP
        // (`0x801EDB40` / `0x801EDB58`; the bar ramp is what the player sees
        // falling hit by hit).
        let survives = {
            let t = &mut self.actors[target_i].battle;
            if !stoned {
                t.damage_accum = t.damage_accum.saturating_add(u32::from(dmg));
                t.arm_hp_bar();
                t.accumulate_hp_bar(i32::from(dmg));
            }
            t.damage_accum < u32::from(t.hp)
        };
        // The landed hit's rumble, after the Spirit accrual: a party
        // defender takes the full jolt, a party attacker a lighter one
        // (stored second, so it wins when both seats are party).
        // PORT: FUN_801EC3E4 (`0x801EDCD0..0x801EDD58`, the hit's rumble)
        if !stoned {
            self.melee_rumble(
                attacker,
                target,
                legaia_engine_system::rumble::battle_writes::HIT_PARTY_STRUCK,
                legaia_engine_system::rumble::battle_writes::HIT_PARTY_ATTACKS,
            );
        }
        // The kill check's Seru absorb (`0x801EE1C0..0x801EE2E8`), ahead of
        // the impact tint as in retail - its `rand()` sits between the
        // damage rolls and the tint. Retail reaches the kill compare only on
        // a hit its per-hit gates (`0x801EE134..0x801EE1A4`) pass, which the
        // caller has decided as `kill_check` (see `seru_absorb`'s module
        // note); the compare itself is the accumulated total against live
        // HP (`sltu v0,a0,a2` at `0x801EE1CC`).
        let absorbed_now = kill_check && !survives && self.roll_seru_absorb(attacker, target);
        // Surface the strike for HUD damage popups.
        self.battle.hit_fx.push(BattleHitFx {
            target_slot: target,
            amount: dmg,
            is_heal: false,
            is_crit: false,
            numeral_only: false,
        });
        // The impact-tint triple on the struck actor (`FUN_801EC3E4`
        // `0x801EE3D4..0x801EE43C`): the acting record's `+0x7A` class,
        // gated `0 < class < 6`. The routine has no exit ahead of this arm
        // - every connecting swing reaches it, so a Stone-absorbed hit
        // tints too. Party and monster attackers alike: the monster's basic
        // swing goes through the same routine with its archive entry as
        // the record.
        // REF: FUN_801EC3E4 (`sltiu v0,v0,0x6` at 0x801EE3E0)
        let class = self.attacker_impact_class(attacker_i);
        if class < legaia_engine_battle::move_power::IMPACT_CLASS_LIMIT {
            self.arm_impact_tint(target_i, class);
        }
        // The kind ladder's `5` arm (the Rot roll) jolts a party defender
        // ahead of its immunity test, whether or not the roll lands.
        // PORT: FUN_801EC3E4 (`0x801EE514..0x801EE568`, the Rot arm's rumble)
        if class == 5 && target < self.party.party_count {
            self.battle_rumble(legaia_engine_system::rumble::battle_writes::ROT_PARTY_STRUCK);
        }
        self.roll_melee_status_arm(class, target);
        // The reaction this strike commits on the defender (retail's `s7`,
        // committed to the defender's `+0x1DA`); the grunt below compares it
        // against the defender's block entry.
        let committed_reaction = if dmg > 0 {
            self.melee_reaction_entry(attacker_i, target_i, power_byte, kill_check, absorbed_now)
        } else {
            None
        };
        let committed_reaction = committed_reaction.filter(|_| !block.mystic);
        // The Mystic Shield's tail runs on a hit that lands too: the shield
        // was up for this swing and a block breaker overturned it. Every arm
        // of the routine falls into `0x801EEB60`, whose test is the shield
        // word and the attacker's clip below `0x10` alone, so the defender
        // turns onto the attacker (`0x801EEBB8..0x801EEBEC`), Stoned or not,
        // whether or not a block pose then plays.
        // PORT: FUN_801EC3E4 (`0x801EEB60..0x801EEBEC`, the Mystic tail on a landed hit)
        if block.mystic {
            self.mystic_tail(target_i, attacker_i);
        }
        // The grunt reads the pick ahead of the broken block's pose, and only
        // on the arm that lands the total (`0x801EEA7C..0x801EEB5C` sits
        // behind the apply at `0x801EE9F8`; the pose override follows at
        // `0x801EEBF0`).
        let grunt_reaction = committed_reaction.filter(|_| kill_check);
        // A broken block still plays the block pose on a defender left
        // standing (`0x801EEBF0..0x801EEC30`, after every other pick).
        // PORT: FUN_801EC3E4 (`0x801EEBF0..0x801EEC30`, the broken block's pose)
        let committed_reaction = match self.actors.get(target_i) {
            Some(t) if block.broken && t.battle.damage_accum < u32::from(t.battle.hp) => self
                .battle_reaction_map(target_i)
                .map(|m| m[4])
                .filter(|&e| e != 0),
            _ => committed_reaction,
        };
        // ... and its sound.
        self.fire_melee_impact_cue(attacker, target, grunt_reaction);
        // The flinch is staged for a target still standing on the accumulated
        // total (`target[+0x0] < hp`, `0x801EEC18..0x801EEC30`).
        if let Some(entry) = committed_reaction {
            self.commit_melee_reaction(target_i, attacker_i, entry);
        }
        (dmg, kill_check)
    }

    /// The melee kernel's reaction commit on the defender
    /// (`0x801EEC34..0x801EECBC`): a non-zero `s7` on a defender that is not
    /// Stoned (`+0x16E` bit `0x4`, `0x801EEC58..0x801EEC64`) is staged into
    /// `+0x1DA`, and the defender is **turned to face the attacker** -
    /// `FUN_80019B28(defender[+0x40], defender[+0x3C], attacker[+0x38],
    /// attacker[+0x34]) & 0xFFF` stored to the defender's `+0x46`
    /// (`0x801EEC94..0x801EECBC`). The bearing runs from the defender's body
    /// pair to the attacker's live pair with no half turn, the opposite end
    /// of the attacker's own `+ 0x800` facing recompute, so the two stand
    /// face to face. Nothing turns the defender back: a struck monster keeps
    /// the heading for the rest of the fight, and case 8's dead-target yaw
    /// (`-target[+0x46]`) frames the killed one from it
    /// (`player_steal_skeleton_banner` reads its skeleton turned onto Vahn).
    ///
    /// PORT: FUN_801EC3E4 (`0x801EEC34..0x801EECBC`, the defender's reaction
    /// commit and turn)
    pub(super) fn commit_melee_reaction(&mut self, target_i: usize, attacker_i: usize, entry: u8) {
        if entry == 0
            || self.raw_status_word(target_i as u8)
                & legaia_engine_battle_vm::status_effects::display_flags::STONE
                != 0
        {
            return;
        }
        // On retail's cadence the kernel only stages: `+0x1DA = s7`,
        // `+0x1DC |= 5`, and the turn onto the attacker. The defender's own
        // next node tick makes the cut (its lock, its `+0x0E` carry) after
        // its advance (`World::commit_staged_battle_reaction`), which is a
        // pass on for a seat the anim walk has already passed.
        // PORT: FUN_801EC3E4 (`0x801EEC34..0x801EEC8C`, the defender's stage)
        if self.battle_reaction_waits_for_node_tick() {
            self.stage_battle_reaction_entry(target_i, entry, 5);
            self.turn_defender_to_attacker(target_i, attacker_i);
            return;
        }
        // The stage ORs `5` into the defender's `+0x1DC` and its next tick
        // takes bit 0 to the cut, which an entry carrying the `+0x76` lock
        // refuses (`lbu v0,0x76(s3); bne v0,zero,0x80047a48` at
        // `0x80047940..0x80047948`): the locked clip plays on, and its
        // natural end reads bit 2 and commits idle over the staged byte
        // (`sb zero,0x1da` at `0x80047B44`), so the reaction never plays.
        // No reaction entry carries the lock (flinch, block, knockdown and
        // get-up read `0` on every monster record and party file); the
        // locked entries are walks and attack clips, so this is a seat
        // struck inside its own swing. The turn onto the attacker is the
        // kernel's and stands either way.
        // PORT: FUN_80047430 (`0x800478EC..0x80047948`, the bit-0 cut's lock)
        let refused = self.actors.get(target_i).is_some_and(|a| {
            a.battle_animation.as_ref().is_some_and(|p| {
                let (frames, lock) = p
                    .hit_source()
                    .map_or(([0; 4], 0), |s| (s.event_frames, s.event_lock));
                !p.finished()
                    && legaia_engine_battle_vm::battle_action::mid_clip_cut(
                        a.battle.flag_bits.0 | 5,
                        &frames,
                        None,
                        lock,
                        p.current_frame(),
                    )
                    .is_none()
            })
        });
        if refused {
            self.turn_defender_to_attacker(target_i, attacker_i);
            return;
        }
        // The outgoing clip's cut displacement. The kernel's stage ORs `5`
        // into the defender's `+0x1DC`, and its next anim tick takes bit 0
        // straight to the cut (`0x800478F4..0x800478F8` -> `0x80047940`): the
        // clip it is leaving moves it along its facing by that entry's
        // `+0x0E`, pro-rated by the cursor's whole frame, unless the entry's
        // `+0x76` event lock is set (`+0x228` taken as clear, as on the
        // attacker's event path). So a guarding party member struck mid-block
        // slides back the share of the block it played, every hit of a
        // string: `jou_theeder_v3_strike`'s Vahn steps `(-39, -134)` on each
        // re-commit, and the attacker's walk follows him.
        // The engine installs the reaction now, where retail's tick first
        // advances the outgoing cursor once more and cuts on that frame.
        let cut = self.outgoing_clip_cut(target_i);
        self.commit_battle_reaction_entry(target_i, entry);
        self.turn_defender_to_attacker(target_i, attacker_i);
        // The cut runs on the tick after the stage, so it steps along the
        // heading the stage just turned the defender onto.
        self.step_clip_cut(target_i, cut);
    }

    /// The displacement the bit-0 cut of `slot`'s playing clip owes: that
    /// entry's `+0x0E`, the frame the cut lands on and the stream's frame
    /// count. `None` for a clip with no step, one whose `+0x76` event lock is
    /// set, or a one-shot held past its natural end (it has had its whole
    /// `+0x0E`; retail committed the queued clip there, and that clip is what
    /// the cut would read). Read before the new clip is installed.
    // PORT: FUN_80047430 (`0x80047940..0x80047A28`, the bit-0 cut)
    pub(in crate::world) fn outgoing_clip_cut(&self, slot: usize) -> Option<(i16, i16, u8)> {
        let vsyncs = self.battle.anim_pass_vsyncs.max(1);
        let a = self.actors.get(slot)?;
        let p = a.battle_animation.as_ref()?;
        let step = p.end_root_step();
        let locked = p.hit_source().is_some_and(|s| s.event_lock != 0);
        if p.finished() {
            return None;
        }
        let frame = p.frame_after_vsyncs(a.battle.anim_rate, false, vsyncs);
        (step != 0 && !locked).then(|| (step, frame, p.frame_count().min(255) as u8))
    }

    /// Move `slot`'s live pair by a cut's displacement
    /// ([`Self::outgoing_clip_cut`]) along its current heading.
    // PORT: FUN_80047430 (`0x80047950..0x80047A28`, the cut's pro-rated step)
    pub(in crate::world) fn step_clip_cut(&mut self, slot: usize, cut: Option<(i16, i16, u8)>) {
        let Some((step, frame, frames)) = cut else {
            return;
        };
        let Some(a) = self.actors.get_mut(slot) else {
            return;
        };
        let (sin, cos) = legaia_engine_system::trig::trig12(a.battle.facing_angle);
        let (dx, dz) = legaia_engine_battle_vm::battle_action::motion::event_cut_root_step(
            sin, cos, step, frame, frames,
        );
        a.move_state.world_x = a.move_state.world_x.wrapping_add(dx as i16);
        a.move_state.world_z = a.move_state.world_z.wrapping_add(dz as i16);
    }

    /// The effect-script and cue walks a bit-0 cut's own tick makes on the
    /// clip it is leaving. The stage is installed here ahead of the seat's
    /// slice, which then skips the pass's advance; retail's tick advances
    /// that clip once more and walks its records on the advanced cursor
    /// (`0x80047764`, `0x800478B8`, `0x800478E4`) before the cut at
    /// `0x80047A3C`. PROT 0941's arm 2 cuts the thief's walk to idle on the
    /// pass its cycle opens, and the footfall due on that pass sounds
    /// (`jou_kemaro_v3_steal`: ring cues `0x327` and `0x10` on one frame).
    /// Needs the pass's own length, so only on retail's cadence. A clip held
    /// past its end has had its walks.
    // PORT: FUN_80047430 (`0x800478A8..0x800478E8` ahead of the bit-0 cut)
    pub(in crate::world) fn walk_outgoing_clip(&mut self, slot: usize) {
        if !self.toggles.battle_sm_frame_cadence {
            return;
        }
        let slowed = self.battle_seat_slowed_idle(slot);
        let vsyncs = self.battle.anim_pass_vsyncs.max(1);
        let Some(frame) = self.actors.get(slot).and_then(|a| {
            let p = a.battle_animation.as_ref().filter(|p| !p.finished())?;
            Some(p.frame_after_vsyncs(a.battle.anim_rate, slowed, vsyncs))
        }) else {
            return;
        };
        let gates = self.battle_node_walk_gates();
        if gates.hits_and_effects {
            self.step_actor_effect_script(slot, frame);
        }
        if gates.cues {
            self.step_actor_anim_cues(slot, frame);
        }
    }

    /// Commit the byte staged on `slot` under the `+0x1DC` bump: bit 0 cuts
    /// the playing clip at once, a one-shot parked on its last frame included
    /// (Lu's `0x0E` holds there until PROT 0960's arm 4 stages `0x0C` over
    /// it), and the cut steps the body by the outgoing entry's pro-rated
    /// `+0x0E` ([`Self::outgoing_clip_cut`]).
    // PORT: FUN_80047430 (`0x800478EC..0x80047A40`, the bit-0 cut)
    pub(in crate::world) fn commit_bumped_clip(&mut self, slot: usize) {
        self.walk_outgoing_clip(slot);
        let cut = self.outgoing_clip_cut(slot);
        let commits = |w: &Self| w.actors.get(slot).map(|a| a.battle_clip_commits);
        let before = commits(self);
        self.commit_staged_battle_anim(slot);
        if commits(self) == before {
            self.commit_staged_battle_anim_at_boundary(slot);
        }
        if commits(self) != before {
            self.step_clip_cut(slot, cut);
        }
    }

    /// The Mystic Shield's tail (`0x801EEB60..0x801EEBEC`), on every swing the
    /// shield was up for, blocked or broken. It stores a root speed of `-4`
    /// into the first entry of monster record 0's clip table - `lw v0,
    /// 0x801C9348` / `lw v1,0x4c(v0)` / `sh -4,0xc(v1)` at
    /// `0x801EEBA4..0x801EEBB4` - the idle of the monster on seat 3, whoever
    /// was struck. The entry is archive RAM, so the store stands for the rest
    /// of the fight: a negative speed steps every pass with no range test
    /// (`bltz` at `0x80047D3C`), and that monster backs off along its facing
    /// whenever it idles. Then it turns the defender onto the attacker.
    ///
    /// PORT: FUN_801EC3E4 (`0x801EEB9C..0x801EEBEC`, the Mystic tail's root-speed store and turn)
    fn mystic_tail(&mut self, target_i: usize, attacker_i: usize) {
        const MYSTIC_IDLE_ROOT_SPEED: i16 = -4;
        let off = legaia_actor_formats::monster_archive::ENTRY_ROOT_SPEED_OFFSET;
        if let Some(e) = self.cast_seat_map().engine(3)
            && let Some(a) = self.actors.get_mut(usize::from(e))
        {
            if let Some(clips) = a.battle_action_clips.as_mut()
                && let Some(Some(idle)) = std::sync::Arc::make_mut(clips).get_mut(0)
                && let Some(b) = idle.effect_script.get_mut(off..off + 2)
            {
                b.copy_from_slice(&MYSTIC_IDLE_ROOT_SPEED.to_le_bytes());
            }
            // The playing idle reads the entry each pass.
            if a.battle.current_anim == 0
                && let Some(p) = a.battle_animation.as_mut()
            {
                p.set_root_speed(MYSTIC_IDLE_ROOT_SPEED);
            }
        }
        self.turn_defender_to_attacker(target_i, attacker_i);
    }

    /// The bearing half of [`Self::commit_melee_reaction`], which the Mystic
    /// Shield's tail runs too ([`Self::mystic_tail`]).
    fn turn_defender_to_attacker(&mut self, target_i: usize, attacker_i: usize) {
        let (Some(t), Some(a)) = (self.actors.get(target_i), self.actors.get(attacker_i)) else {
            return;
        };
        let (bx, bz) = t
            .battle
            .seat
            .unwrap_or((t.move_state.world_x, t.move_state.world_z));
        let facing = legaia_engine_battle_vm::battle_action::bearing_12bit_approx(
            bz,
            bx,
            a.move_state.world_z,
            a.move_state.world_x,
        ) & 0xFFF;
        self.actors[target_i].battle.facing_angle = facing;
    }

    /// The reaction one connecting melee hit commits on its defender -
    /// `FUN_801EC3E4`'s `s7`, not the damage primitive `FUN_800402F4`'s rule
    /// (which always knocks a survivor with a get-up entry down).
    ///
    /// * The default is a **flinch on the struck half**: the power byte's
    ///   defence half (`(byte - 0x0C) % 10 < 5`, the test the damage roll
    ///   uses) picks the high flinch `+0x1EF` or the low one `+0x1F0`
    ///   (`0x801EDE18..0x801EDE78`), and a record carrying only one of the
    ///   two falls back to it (`0x801EDE98..0x801EDEBC`).
    /// * Only a hit that reaches the kill compare (`kill_check`, the per-hit
    ///   gates `0x801EE128..0x801EE1A4`) can escalate. The War God Icon
    ///   carry (apply mode `0xFF`) never does: its `beq v0,v1,0x801EE3B8` at
    ///   `0x801EE12C` lands one instruction past the knockdown load at
    ///   `0x801EE3B4`, so the carried hit keeps the flinch - its callers pass
    ///   `kill_check = false`.
    /// * A **killing** total takes the knockdown `+0x1F1` unless a Seru sits
    ///   staged in `ctx[+0x269]` (`bne v0,zero,0x801EE3BC` at `0x801EE350`,
    ///   which jumps over the load at `0x801EE374`). On a party blow on a
    ///   monster, the absorb block runs first: a roll that stages the Seru
    ///   this hit loads the knockdown itself when the record carries a
    ///   get-up entry (`0x801EE2EC..0x801EE304`), and the first-monster-id
    ///   `0xB3` arm (`0x801EE30C..0x801EE338`) forces entry `2`. So an
    ///   absorbing kill on a monster with no get-up animation **flinches**,
    ///   and one with a get-up knocks down (the clip ladder's death arm then
    ///   swaps in the get-up so the fallen Seru rises for the absorb).
    /// * A surviving defender with a get-up entry takes the knockdown when
    ///   the combo total exceeds a quarter of its max HP or leaves it under
    ///   a quarter (`0x801EE380..0x801EE3B4`); any other survivor keeps the
    ///   flinch.
    ///
    /// Not modelled: the `0xB3` arm's side write
    /// (`sb 0x10` through monster record 0's `+0x54` -> `+0x88`, at
    /// `0x801EE338`).
    ///
    /// PORT: FUN_801EC3E4 (`0x801EDE18..0x801EDEBC`, `0x801EE1C0..0x801EE3B8`,
    /// the reaction pick)
    /// The retail-compare seed's amount for a party swing on `target`
    /// ([`legaia_engine_battle_loop::battle_state::BattleState::forced_melee_hits`] /
    /// `forced_melee_total`), or `rolled` when no seed covers it.
    fn forced_melee_amount(&mut self, target: u8, clip: u8, rolled: u16, kill_check: bool) -> u16 {
        // The newest pushes are the capture clip's own: a hit from another
        // clip that reaches them is one retail's string did not land
        // (`BattleState::forced_melee_own_clip`).
        let reserved = self.battle.forced_melee_own_clip.is_some_and(|(own, n)| {
            own != clip && self.battle.forced_melee_hits.len() <= usize::from(n)
        });
        let known = if !reserved
            && self
                .battle
                .forced_melee_hits
                .front()
                .is_some_and(|&(slot, _)| slot == target)
        {
            self.battle
                .forced_melee_hits
                .pop_front()
                .map(|(_, a)| a)
                .filter(|&a| a != 0)
        } else {
            None
        };
        let Some((_, total)) = self.battle.forced_melee_total.filter(|&(s, _)| s == target) else {
            return known.unwrap_or(rolled);
        };
        let accum = self
            .actors
            .get(usize::from(target))
            .map_or(0, |a| a.battle.damage_accum);
        let left = total.saturating_sub(accum);
        if kill_check {
            return left.min(u32::from(u16::MAX)) as u16;
        }
        // What the ring still knows of this victim's later hits is theirs:
        // an unknown hit leaves it room, and the last unknown one ahead of
        // a known tail takes what the total leaves after it, so a string
        // whose closing amount the ring still holds lands that amount
        // (`battle_melee_hit_spark`: two expired pushes, then the art's
        // `15` of `29`).
        let later: Vec<u16> = self
            .battle
            .forced_melee_hits
            .iter()
            .filter(|&&(slot, _)| slot == target)
            .map(|&(_, a)| a)
            .collect();
        let known_later: u32 = later.iter().map(|&a| u32::from(a)).sum();
        if known.is_none() && !later.is_empty() && later.iter().all(|&a| a != 0) {
            return left.saturating_sub(known_later).min(u32::from(u16::MAX)) as u16;
        }
        let amount = known.unwrap_or(rolled);
        // Leave the closing hit at least one point of the total.
        u32::from(amount).min(left.saturating_sub(known_later + 1)) as u16
    }

    pub(super) fn melee_reaction_entry(
        &self,
        attacker: usize,
        target: usize,
        power_byte: u8,
        kill_check: bool,
        absorbed_now: bool,
    ) -> Option<u8> {
        let [high, low, knockdown, getup, _] = self.battle_reaction_map(target)?;
        let mut s7 =
            if legaia_engine_battle_vm::battle_formulas::physical_defense_is_udf(power_byte) {
                high
            } else {
                low
            };
        if low == 0 {
            s7 = high;
        }
        if high == 0 {
            s7 = low;
        }
        if kill_check {
            let t = &self.actors.get(target)?.battle;
            let accum = t.damage_accum;
            let hp = u32::from(t.hp);
            if accum >= hp {
                // Seat classes by identity, as the absorb roll reads them.
                let party_blow_on_monster = self.actors.get(target)?.battle_monster_id.is_some()
                    && self
                        .actors
                        .get(attacker)
                        .is_some_and(|a| a.battle_monster_id.is_none());
                if party_blow_on_monster {
                    if absorbed_now && getup != 0 {
                        s7 = knockdown;
                    }
                    if self.battle_first_monster_byte() == 0xB3 {
                        s7 = 2;
                    }
                }
                if self.battle_ctx.absorbed_seru == 0 {
                    s7 = knockdown;
                }
            } else if getup != 0 {
                let quarter = u32::from(t.max_hp >> 2);
                if quarter < accum || hp - accum < quarter {
                    s7 = knockdown;
                }
            }
        }
        (s7 != 0).then_some(s7)
    }

    /// The melee kernel's block decision for one hit: `Some(block entry)`
    /// when the defender blocks it. The roll itself is
    /// [`vm::battle_formulas::block_roll`]; around it sit the routine's own
    /// gates, in its order:
    ///
    /// * no roll (and no draw) without a block entry or once the
    ///   accumulated total has reached the defender's HP (`0x801EC5BC`,
    ///   `0x801EC5CC..0x801EC5DC`);
    /// * a defender already holding its block pose with the reaction timer
    ///   running keeps blocking (`0x801EC93C..0x801EC984`), and one mid-way
    ///   through any other reaction cannot block - the juggle arm clears
    ///   `s7` (`0x801ECA20..0x801ECA68`). Both read the defender's `+0x1F7`
    ///   juggle window as the last anim tick wrote it
    ///   ([`crate::world::Actor::battle_juggle_window`]);
    /// * a party attacker carrying ability bit `0x4000` cancels the block
    ///   after the verdict (`0x801ECAFC..0x801ECB5C`).
    ///
    /// Both granting arms rumble the controller before that cancel
    /// ([`Self::melee_rumble`]).
    ///
    /// The approach terms `ctx[+0x6D2]` / `+0x6D4` are
    /// [`legaia_engine_battle_loop::battle_state::BattleState::attack_ramp`] / `guard_ramp`
    /// ([`Self::track_block_approach_terms`]); the damage roll that follows
    /// a hit reads the same pair before the kernel zeroes it.
    ///
    /// PORT: FUN_801EC3E4 (`0x801EC5A8..0x801ECB60`, the block gates)
    pub(super) fn roll_block(&mut self, attacker: u8, target: u8, power_byte: u8) -> MeleeBlock {
        use legaia_engine_battle_vm::battle_formulas::{
            ABILITY_BLOCK_BREAK, BlockRoll, BlockSide, block_roll,
        };
        let ti = usize::from(target);
        let none = MeleeBlock::default();
        let Some(block_entry) = self.battle_reaction_map(ti).map(|m| m[4]) else {
            return none;
        };
        let Some(t) = self.actors.get(ti) else {
            return none;
        };
        let reacting = t.battle_juggle_window;
        let in_block = t.battle_reaction_entry == Some(block_entry);
        let side = |w: &Self, slot: u8| -> BlockSide {
            let i = usize::from(slot);
            BlockSide {
                spd: w.battle.speed.get(i).copied().unwrap_or(0),
                atk: w.battle.attack.get(i).copied().unwrap_or(0),
                status: w.raw_status_word(slot),
                ability: (slot < w.party.party_count).then(|| w.party_ability_word(i)),
            }
        };
        let roll = BlockRoll {
            attacker: side(self, attacker),
            defender: side(self, target),
            attack_ramp: self.battle.attack_ramp,
            guard_ramp: self.battle.guard_ramp,
            power_byte,
            defender_spirit: self.battle.guarding.get(ti).copied().unwrap_or(false),
            attacker_art_slot: self
                .actors
                .get(usize::from(attacker))
                .is_some_and(|a| a.battle.current_anim == vm::anim_vm::DYNAMIC_ART_SLOT_B),
        };
        // The roll's own gate: `lw v0,0x0(a3)` / `sltu` at `0x801EC5D0` skips
        // it for a defender the total has already reached; the juggle arm
        // below reads the pose regardless.
        let can_roll = t.battle.damage_accum < u32::from(t.battle.hp);
        let seed = self.rng_state;
        let accum = t.battle.damage_accum;
        let granted = block_entry != 0 && can_roll && block_roll(&roll, &mut || self.next_rand());
        // `LEGAIA_DIAG_BLOCKS`: the roll's inputs and verdict, the engine half
        // of a `--hit-trace` recording's `hits.csv` / `blocks.csv` columns.
        if std::env::var_os("LEGAIA_DIAG_BLOCKS").is_some() {
            eprintln!(
                "block: tick {} att {attacker} tgt {target} seed {seed} a {}/{} d {}/{} ramps {}/{} spirit {} entry {block_entry} juggle {reacting} accum {} granted {granted} dability {:?} dstatus {:#x}",
                self.clock.display_frames,
                roll.attacker.spd,
                roll.attacker.atk,
                roll.defender.spd,
                roll.defender.atk,
                roll.attack_ramp,
                roll.guard_ramp,
                roll.defender_spirit,
                accum,
                roll.defender.ability,
                roll.defender.status,
            );
        }
        let mut blocked = granted;
        // A block the roll grants jolts the controller (`0x801EC890..
        // 0x801EC91C`), as does the juggle-window arm that forces one
        // (`0x801EC974..0x801ECA00`) - both ahead of the block-break cancel.
        let (defends, attacks) = (
            legaia_engine_system::rumble::battle_writes::BLOCK_PARTY_DEFENDS,
            legaia_engine_system::rumble::battle_writes::BLOCK_PARTY_ATTACKS,
        );
        if blocked {
            self.melee_rumble(attacker, target, defends, attacks);
        }
        if block_entry == 0 {
            // No block pose to hold; the Mystic arm below is all that is left.
        } else if in_block && reacting {
            // `0x801EC960..0x801EC970`: only a defender still standing on the
            // total keeps the pose; a spent one keeps the roll's verdict.
            if can_roll {
                blocked = true;
                self.melee_rumble(attacker, target, defends, attacks);
            }
        } else if reacting {
            blocked = false;
        }
        // The Mystic Shield (`_DAT_8007BD84`, `0x801ECA84..0x801ECAF8`) stops
        // every plain swing whoever swings it, block pose or none: an attacker
        // on a clip below `0x10` is blocked, and a committed art passes.
        // PORT: FUN_801EC3E4 (`0x801ECA84..0x801ECAF8`, the Mystic Shield)
        let mystic = self.battle.monster_ai_state.flag_bd84 != 0
            && self
                .actors
                .get(usize::from(attacker))
                .is_some_and(|a| a.battle.current_anim < 0x10);
        if mystic {
            blocked = true;
            // Its rumble (`0x801ECAC8..0x801ECAF8`) is written for every
            // attacker, a monster's swing included. Retail writes it without
            // the Battles vibration test the other arms make; the port keeps
            // that test, so an Off row stays off (a deliberate deviation).
            self.battle_rumble(attacks);
        }
        let broken = blocked
            && roll
                .attacker
                .ability
                .is_some_and(|ab| ab & ABILITY_BLOCK_BREAK != 0);
        if broken {
            blocked = false;
        }
        MeleeBlock {
            entry: blocked.then_some(block_entry),
            roll_granted: granted,
            broken,
            mystic,
        }
    }

    /// The Spirit accrual of the melee body (`0x801EDB80..0x801EDCC8`): as
    /// the shared finisher's, but the percent is masked to a byte
    /// (`andi v0,a2,0xff`), so a hit of 256% of the victim's max HP or more
    /// wraps instead of filling the gauge.
    ///
    /// PORT: FUN_801EC3E4 (`0x801EDB80..0x801EDCC8`, the Spirit accrual)
    fn accrue_melee_spirit_gauge(&mut self, defender_slot: u8, over: u16) {
        let defender_is_party = defender_slot < self.party.party_count;
        let resist = self.defender_resist(defender_slot);
        let damage_ap = self.run_damage_ap();
        let Some(a) = self.actors.get_mut(usize::from(defender_slot)) else {
            return;
        };
        a.battle.spirit_gauge =
            if damage_ap == legaia_engine_battle_vm::battle_formulas::DAMAGE_AP_RETAIL {
                legaia_engine_battle_vm::battle_formulas::melee_spirit_gauge_fill(
                    u32::from(over),
                    a.battle.max_hp,
                    a.battle.spirit_gauge,
                    resist,
                    defender_is_party,
                )
            } else {
                legaia_engine_battle_vm::battle_formulas::spirit_gauge_fill_scaled(
                    u32::from(over),
                    a.battle.max_hp,
                    a.battle.spirit_gauge,
                    resist,
                    defender_is_party,
                    damage_ap,
                )
            };
    }

    /// The drain clip: a monster attacker whose playing record's `+0x77` is
    /// `0x3B` lands `raw * 7 / 4` (`raw` being guard plus the hit, not the
    /// hit alone) and heals itself by what lands, up to its max HP, with the
    /// bar accumulator running the other way (`0x801EDA64..0x801EDB18`).
    /// Returns the hit's new damage.
    ///
    /// PORT: FUN_801EC3E4 (`0x801EDA64..0x801EDB18`, the drain clip)
    fn melee_drain(&mut self, attacker: u8, guard: u32, dmg: u16) -> u16 {
        const DRAIN_CLIP_KEY: u8 = 0x3B;
        let Some(a) = self.actors.get_mut(usize::from(attacker)) else {
            return dmg;
        };
        if a.battle_monster_id.is_none()
            || a.battle_animation.as_ref().map(|p| p.attach_key()) != Some(DRAIN_CLIP_KEY)
        {
            return dmg;
        }
        let raw = guard.wrapping_add(u32::from(dmg)).wrapping_mul(7) >> 2;
        let drained = raw.wrapping_sub(guard);
        let hp = u32::from(a.battle.hp);
        let max_hp = u32::from(a.battle.max_hp);
        a.battle.arm_hp_bar();
        if hp.wrapping_add(drained) > max_hp {
            // The owed delta is read after the HP store (`lhu a1,0x14c(a0)` at
            // `0x801EDADC`), so a heal that reaches the cap owes the bar nothing.
            a.battle.hp = a.battle.max_hp;
        } else {
            a.battle.hp = hp.wrapping_add(drained) as u16;
            a.battle.hp_bar_pending = a.battle.hp_bar_pending.wrapping_sub(drained as i32);
        }
        drained as u16
    }

    /// The status arms of the clip's `+0x7A` selector (`0x801EE448..0x801EE6D0`),
    /// which run for every connecting hit, Stoned or not, after the tint:
    /// `3` Venom and `4` Toxic one in eight, `5` a Rot limb on a party target
    /// whose record carries neither guard bit, `6` Curse one in four.
    ///
    /// A Rot roll that sets a limb not yet set clears the first byte of both
    /// Auto command strings (record `+0x1A7` / `+0x1B7`, `0x801EE660` /
    /// `0x801EE688`), so a strung-out Auto cannot reach for the lost limb.
    ///
    /// PORT: FUN_801EC3E4 (`0x801EE448..0x801EE6D0`, the status arms)
    fn roll_melee_status_arm(&mut self, class: u8, target: u8) {
        use legaia_engine_battle_vm::status_effects::StatusKind;
        let kind = match class {
            3 => (self.next_rand() & 7 == 0).then_some(StatusKind::Venom),
            4 => (self.next_rand() & 7 == 0).then_some(StatusKind::Toxic),
            6 => (self.next_rand() & 3 == 0).then_some(StatusKind::Curse),
            5 if target < self.party.party_count => {
                const ROT_GUARDS: u32 = 0x0100_0000 | 0x1000_0000;
                if self.party_ability_word(usize::from(target)) & ROT_GUARDS != 0 {
                    return;
                }
                let before = self.raw_status_word(target);
                let limb = (self.next_rand() % 3) as u8;
                self.battle.status_effects.apply(target, StatusKind::Rot);
                self.battle.status_effects.set_rot_limb(target, limb);
                if self.raw_status_word(target) != before {
                    let roster = self.party_roster_slot(usize::from(target));
                    if let Some(rec) = self.party.roster.members.get_mut(roster) {
                        rec.clear_auto_command_heads();
                    }
                }
                return;
            }
            _ => None,
        };
        if let Some(kind) = kind {
            self.battle.status_effects.apply(target, kind);
        }
    }

    /// The melee kernel's two-seat rumble shape: `party_struck` when the
    /// defender is a party seat (`sltiu v0,<target>,3`), then
    /// `party_attacks` when the attacker is (`andi v0,s6,0xff; sltiu`),
    /// each behind the Battles vibration row.
    ///
    /// PORT: FUN_801EC3E4 (the block and hit arms' `0x800845C8`-gated stores)
    fn melee_rumble(
        &mut self,
        attacker: u8,
        target: u8,
        party_struck: legaia_engine_system::rumble::BattleRumbleWrite,
        party_attacks: legaia_engine_system::rumble::BattleRumbleWrite,
    ) {
        if target < self.party.party_count {
            self.battle_rumble(party_struck);
        }
        if attacker < self.party.party_count {
            self.battle_rumble(party_attacks);
        }
    }

    /// The defender's `+0x1F7` byte - the **juggle window**. Its one writer
    /// is the anim tick (`FUN_80047430` `0x80047E28..0x80047E54`), every
    /// tick for every actor: `+0x1F7 = (cursor >> 4) < entry[0x10 + idx]`,
    /// `idx` from `FUN_80050E00(entry + 0x10)` - the first event frame of
    /// the clip the actor is playing whenever its list has a zero in
    /// `+0x11..+0x13` ([`vm::battle_action::event_commit_gate_frame`]). So
    /// it is up only before the playing clip's first listed beat, and down
    /// for a clip whose list starts at `0` (every block clip) - not "a
    /// reaction is playing". A four-slot list reads the beat its load
    /// address picks ([`Self::committed_four_slot_beat`]), down when that is
    /// unresolved.
    // REF: FUN_80047430, FUN_80050E00
    pub(in crate::world) fn juggle_window_open(a: &crate::world::Actor) -> bool {
        let (Some(player), Some(head)) =
            (a.battle_animation.as_ref(), a.battle_effect_script.as_ref())
        else {
            return false;
        };
        let Some(list) = head.get(0x10..0x14) else {
            return false;
        };
        let list = [list[0], list[1], list[2], list[3]];
        legaia_engine_battle_vm::battle_action::event_commit_gate_frame(
            &list,
            Self::committed_four_slot_beat(a),
        )
        .is_some_and(|gate| player.current_frame() < i16::from(gate))
    }

    /// Keep the block roll's two approach terms in step with the action SM.
    /// State `0x14` seeds `ctx[+0x6D2]` from the facings it just set
    /// (`0x801E3068..0x801E30C8`), and every pass of the walk-in, `0x19`'s or
    /// the monster chain's `0x15..=0x18`, adds the frame step to
    /// `ctx[+0x6D4]` (`0x801E35CC..0x801E35EC`) - by the SM pass's step
    /// ([`World::battle_sm_frame_dt`]), so the term counts the walk's vsyncs
    /// whatever the cadence. One a pass on retail's cadence, it counted a
    /// third of them at step `3`.
    pub(in crate::world) fn track_block_approach_terms(
        &mut self,
        pre_state: u8,
        out: &legaia_engine_battle_vm::battle_action::StepOutcome,
    ) {
        use legaia_engine_battle_vm::battle_action::{ActionState, StepOutcome};
        if pre_state == ActionState::AttackFace.as_byte() {
            let slot = usize::from(self.battle_ctx.active_actor);
            let Some(a) = self.actors.get(slot) else {
                return;
            };
            let target = usize::from(a.battle.active_target);
            let Some(t) = self.actors.get(target) else {
                return;
            };
            // `diff = attacker[+0x46] - target[+0x46]`, folded to `diff` when
            // it is at least `0x800` and to `0x1000 - diff` below (the `sh`
            // in the `beq` delay slot at `0x801E30A4` stores `diff`, the
            // fall-through overwrites it), then `- 0x800`: the angular
            // distance from face-on, `0..=0x800` - zero when the two face
            // each other, `0x800` for a strike in the back.
            let diff = a.battle.facing_angle.wrapping_sub(t.battle.facing_angle) & 0xFFF;
            let folded = if diff < 0x800 { 0x1000 - diff } else { diff };
            self.battle.attack_ramp = (folded - 0x800) as i16;
            return;
        }
        // The arm at `0x801E35CC` is where every pass of the monster walk-in
        // ends as well: `0x15` and `0x16` leave through it whether they wait
        // or move on (`j 0x801e35cc` at `0x801E3358`, `j 0x801e35d0` at
        // `0x801E34B0`), `0x17` and `0x18` only while their clip has not
        // committed (`bne a0,v1,0x801e35cc` at `0x801E34EC` / `0x801E3540`).
        let moved_on = matches!(out, StepOutcome::Transition { .. });
        let adds = [ActionState::AttackWindup, ActionState::AttackAdvance]
            .iter()
            .any(|s| s.as_byte() == pre_state)
            || !moved_on
                && [
                    ActionState::AttackCloseRange,
                    ActionState::AttackStrike,
                    ActionState::AttackShortStep,
                ]
                .iter()
                .any(|s| s.as_byte() == pre_state);
        if adds {
            let step = self.battle_sm_frame_dt();
            self.battle.guard_ramp = self.battle.guard_ramp.wrapping_add(step);
        }
    }

    /// The melee kernel's juggle counter for a hit on `target`
    /// (`FUN_801EC3E4` `0x801ECA20..0x801ECA80`): `1` when the defender is
    /// playing its block entry (`+0x1D9 == +0x1F3`), one more than the last
    /// hit's while its `+0x1F7` juggle window is up, else `1`.
    ///
    /// PORT: FUN_801EC3E4 (`0x801ECA20..0x801ECA80`, the `ctx[+0x0A]` store)
    pub(in crate::world) fn next_juggle(&self, target: u8) -> u8 {
        let ti = usize::from(target);
        let Some(t) = self.actors.get(ti) else {
            return 1;
        };
        let block_entry = self.battle_reaction_map(ti).map_or(0, |m| m[4]);
        let in_block = block_entry != 0 && t.battle_reaction_entry == Some(block_entry);
        if !in_block && t.battle_juggle_window {
            self.battle.juggle.wrapping_add(1)
        } else {
            1
        }
    }

    /// `matrix[attacker element][defender element]` for a melee hit, as a
    /// percent (`FUN_801EC3E4` `0x801ECF1C..0x801ED07C` resolve the two
    /// elements the way `FUN_801DD864` does: a party seat from the
    /// per-character table, any other seat from its monster record `+0x1D`).
    /// `100` when the affinity tables are not installed or an element does
    /// not resolve.
    pub(in crate::world) fn melee_affinity_pct(&self, attacker: u8, target: u8) -> u8 {
        let Some(aff) = self.tables.element_affinity.as_ref() else {
            return 100;
        };
        match (
            self.battle_slot_element(attacker),
            self.battle_slot_element(target),
        ) {
            (Some(a), Some(d)) => aff.affinity_pct(a, d).unwrap_or(100),
            _ => 100,
        }
    }

    /// The melee kernel's Safe Escape fold (`FUN_801EC3E4`
    /// `0x801ECF74..0x801ED07C`): a **party** defender whose pending
    /// category is the Run band (`+0x1DE == 5`) has its guard roll tripled
    /// as the Spirit stance's is, when any member counted by the seated
    /// party byte `ctx[+0x00]` carries record `+0xF8` bit `0x200000`
    /// (accessory passive `0x35` Safe Escape). The loop walks every seated
    /// member's record with no HP test (`0x801ED000..0x801ED04C`); a monster
    /// defender skips the fold (`sltiu v0,a1,0x3` at `0x801ECF78`).
    ///
    /// The engine stamps category `5` on a member only at its dispatch,
    /// where retail's Run confirm stamps the whole party at commit, so the
    /// round's pending Run stands in for the byte as well.
    ///
    /// PORT: FUN_801EC3E4 (`0x801ECF74..0x801ED07C`, the `s3` count)
    pub(in crate::world) fn safe_escape_guards(&self, target: u8) -> bool {
        let party_count = self.party.party_count.clamp(1, 3);
        if target >= party_count {
            return false;
        }
        let fleeing = self
            .actors
            .get(usize::from(target))
            .is_some_and(|a| a.battle.action_category == 5)
            || matches!(
                self.battle.round_flow.pending.get(usize::from(target)),
                Some(Some(
                    legaia_engine_battle_loop::round_flow::PendingPartyAction::Run
                ))
            );
        fleeing
            && (0..usize::from(party_count))
                .any(|m| self.party_ability_word_f8(m) & ABILITY_F8_SAFE_ESCAPE != 0)
    }

    /// A party member's second ability word - the character record's
    /// `+0xF8` u32 (`0x80084140 + id*0x414 + 0x6C0`).
    pub(in crate::world) fn party_ability_word_f8(&self, member: usize) -> u32 {
        self.party
            .roster
            .members
            .get(self.party_roster_slot(member))
            .map(|r| {
                let b = r.ability_bits();
                u32::from_le_bytes([b[4], b[5], b[6], b[7]])
            })
            .unwrap_or(0)
    }

    /// A party member's ability word - the character record's `+0xF4` u32,
    /// the bitfield `FUN_801EC3E4` reads as `0x80084140 + id*0x414 + 0x6BC`.
    pub(in crate::world) fn party_ability_word(&self, member: usize) -> u32 {
        self.party
            .roster
            .members
            .get(self.party_roster_slot(member))
            .map(|r| {
                let b = r.ability_bits();
                u32::from_le_bytes([b[0], b[1], b[2], b[3]])
            })
            .unwrap_or(0)
    }

    /// Land the accumulated combo total on `target`'s live HP - retail's one
    /// `+0x14C` write per combo (`0x801EEA10..0x801EEA3C`: `hp - total`,
    /// floored at zero) followed by the accumulator clear (`0x801EEA74`).
    /// The bar was seeded hit by hit, so this does not touch it.
    ///
    /// PORT: FUN_801EC3E4 (`0x801EE9F8..0x801EEA78`, the apply arm)
    pub fn apply_combo_total(&mut self, target: u8) {
        let Some(a) = self.actors.get_mut(target as usize) else {
            return;
        };
        let total = a.battle.damage_accum;
        a.battle.damage_accum = 0;
        // `sw a1,BD14` and the readout flag `0x78` at `0x801EEA64..0x801EEA78`,
        // ahead of any test of the total: the readout pass opens the cluster
        // on the flag, and the records fold reads the total.
        self.battle_ctx.combo_total = total;
        self.battle_ctx.combo_readout_up = true;
        if total == 0 {
            return;
        }
        let before = a.battle.hp;
        a.battle.hp = if total < u32::from(before) {
            before - total as u16
        } else {
            0
        };
        if a.battle.max_hp > 0 && a.battle.hp == 0 {
            // An expansion boss script's last stand (never without a pack).
            if before > 0 && self.expansion_survives_lethal(usize::from(target)) {
                self.actors[usize::from(target)].battle.hp = 1;
                return;
            }
            self.actors[usize::from(target)].battle.liveness = 0;
        }
    }

    /// The melee kernel's own sound - retail's `FUN_801EC3E4` tail
    /// (`0x801EEA80..0x801EEBEC`), **one** of two emissions, selected by the
    /// `_DAT_8007BD84` word:
    ///
    /// * **zero** - every ordinary battle: the battle-start sweep
    ///   `FUN_80055B6C` and the round reset `FUN_8004CE2C` both store zero
    ///   there and no dumped routine stores anything else - takes the
    ///   per-character **grunt**, `FUN_8003D53C(0x1D, chan, dur)` at
    ///   `0x801EEB44`, the seat's 1-based character id (`DAT_8007BD10[seat]`)
    ///   selecting `(0, 0x26)` Vahn / `(4, 0x2E)` Noa / `(6, 0x1A)` Gala
    ///   (`0x801EEAD0..0x801EEB40`); clip slot `0x1D` = `XA30`, the
    ///   ten-channel mono grunt bank. The fall-through re-reads the word at
    ///   `0x801EEB60` and, still zero, skips the cue at `0x801EEB68`.
    /// * **non-zero**: `bne v0,zero,0x801EEB70` at `0x801EEAC8` jumps over
    ///   the grunt into the cue path - `0x10C` through the battle overlay's
    ///   one sound funnel `FUN_8004FE5C` ([`legaia_engine_battle::sfx_cue::route_sfx_cue`])
    ///   with the **target's actor-table index as the category**
    ///   (`0x801EEBD8`, `s4 = attacker[+0x1DD]`), so the two sides sound
    ///   different by construction: a struck party member takes the CD-XA
    ///   voice leg (`XA27` channel 4), a struck monster the runtime ring leg
    ///   (`0x2A8`).
    ///
    /// The engine mirrors the word as `MonsterAiState::flag_bd84` - the same
    /// cell the damage finisher reads as the enemy-defender halve and the
    /// `0xB4` boss-intro cast gates on.
    ///
    /// The grunt is the **block** grunt, not a swing sound: it goes out only
    /// when the reaction the strike commits on the defender (`s7`, the pose
    /// byte stored to the defender's `+0x1DA`) is non-zero and equals the
    /// defender's `+0x1F3` - its block entry (tag `0x0B`) -
    /// `0x801EEA88..0x801EEAA0`. `committed_reaction` is that byte; `None`
    /// when the strike commits no reaction. An ordinary swing commits the
    /// `+0x1EF` flinch or the `+0x1F1` knockdown and is silent here (a
    /// capture of four party swings took the skip every time, see
    /// `docs/subsystems/battle-action.md`). Firing it on every strike was the
    /// port's repeated "block" sound. The grunt also waits for no one-shot
    /// to be sounding: the drive word `_DAT_8007BC20 < 2` (`0x801EEAA8..
    /// 0x801EEAB8`, the `xa_flag` debug counter,
    /// [`crate::world::AudioState::battle_xa_busy_frames`]); a blocked hit
    /// inside the last clip falls through to the cue arm's test. The cue arm
    /// keeps its retail gates: the attacker playing a plain action-table clip
    /// (`+0x1D9 < 0x10`, `0x801EEB88`) and, inside the funnel, no data
    /// stream read in flight (`FUN_8003DE7C(1) == 0` at `0x8004FE9C`,
    /// [`Self::battle_stream_read_in_flight`]).
    ///
    /// The ring is transient by design. Its slots are drained in retail by
    /// `FUN_80016B6C`, which the port does not model (the hosts' own SFX
    /// scheduler is the drain), and the only state a persistent ring would
    /// carry across calls is the `last_played` dedupe word that same drainer
    /// maintains - so a stored ring would sit at zero and dedupe nothing.
    ///
    /// PORT: FUN_801EC3E4 (`0x801EEA80..0x801EEBEC`, the two sound sites)
    // REF: FUN_8003DE7C (the funnel's stream-read gate)
    pub(super) fn fire_melee_impact_cue(
        &mut self,
        attacker: u8,
        target: u8,
        committed_reaction: Option<u8>,
    ) {
        let category = self.retail_actor_category(attacker);
        if self.battle.monster_ai_state.flag_bd84 == 0 {
            // The grunt arm. `XA30` channel + read span per character id
            // (`DAT_8007BD10[seat]`, 1-based); a monster seat names no
            // character and falls out of the switch silent (`0x801EEAFC`).
            // Gated on the strike committing the defender's block entry
            // (`s7 != 0 && s7 == defender[+0x1F3]`).
            let block_entry = self
                .battle_reaction_map(target as usize)
                .map(|m| m[4])
                .unwrap_or(0);
            let blocked = committed_reaction.is_some_and(|r| r != 0 && r == block_entry);
            let clip_sounding = self.audio.battle_xa_busy_frames != 0;
            if category < 3 && blocked && !clip_sounding {
                let char_id = self.party_roster_slot(attacker as usize) as u8 + 1;
                let grunt = match char_id {
                    1 => Some((0u32, 0x26u32)),
                    2 => Some((4, 0x2E)),
                    3 => Some((6, 0x1A)),
                    _ => None,
                };
                if let Some((channel, duration_sectors)) = grunt {
                    self.push_battle_xa_cue(legaia_engine_system::sound_state::XaVoiceClip {
                        clip: GRUNT_CLIP_SLOT,
                        channel,
                        duration_sectors,
                    });
                }
            }
            return;
        }
        // The cue arm: `0x10C` through the funnel, gated on the **attacker**
        // playing a plain action-table clip (`lbu v0,0x1d9(v0)` off
        // `0x801C9370[s6]`, `0x801EEB88`), with the **target's** index as the
        // category (`andi s1,s4,0xff` / `move a1,s1`, `s4 = attacker[+0x1DD]`
        // loaded at `0x801EC450`). The funnel switches legs on that index, in
        // retail's actor-table space (party `0..=2`, monsters `3..=7`): a
        // struck party member raises the `XA27` sting, a struck monster the
        // `0x2A8` runtime row keyed through its own render-node category.
        let attacker_anim = self
            .actors
            .get(attacker as usize)
            .map(|a| a.battle.current_anim)
            .unwrap_or(0);
        if attacker_anim >= 0x10 {
            return;
        }
        let target_category = self.retail_actor_category(target);
        self.route_battle_cue(MELEE_IMPACT_CUE as u16, target_category);
    }
}

#[cfg(feature = "test-drivers")]
impl World {
    /// Consume the effect-record skip strobe on `slot`
    /// ([`Self::consume_effect_skip_strobe`], `FUN_801DEA50`'s skip arm).
    pub fn drive_consume_effect_skip_strobe(&mut self, slot: usize) {
        self.consume_effect_skip_strobe(slot);
    }
}

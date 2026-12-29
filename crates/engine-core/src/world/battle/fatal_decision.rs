//! PROT 0954 (Fatal Decision) on the world: the battle side of
//! [`legaia_engine_cast::cast_fatal_decision`] - the seats it reads, the
//! records it seats and moves, the stop prompt and the outcome banner, and
//! the sixteen outcomes on the victim.
//!
//! The body owns its records: [`World::spawn_cast_module_fx`] stages none of
//! them at the pager seam, and each is seated on the pass its arm spawns it,
//! labelled so the arms that write into a spawned part (the wheel icons'
//! `+0x14` / `+0x16`, the landed icon's `+0x72`, the `flags |= 8` retires)
//! reach the same part.

use super::cast_band::BATTLE_TABLE_SLOTS;

use super::*;
use legaia_engine_battle_loop::cast_band::CastModuleCodeRun;
use legaia_engine_cast::cast_fatal_decision as fd;

/// Arm 7's flash (`FUN_80024E80(0x801D9070, 1)`): kind `1`, a `0x20`-frame
/// ramp from white to black, no hold.
fn landing_flash() -> legaia_engine_system::fade::FadeTemplate {
    legaia_engine_system::fade::FadeTemplate {
        kind: 1,
        duration: 0x20,
        start_rgb: [0xFF; 3],
        end_rgb: [0; 3],
        mode: [0, 0, 1],
    }
}

struct Host<'a> {
    world: &'a mut World,
    caster: u8,
    victim: u8,
}

impl fd::FatalDecisionHost for Host<'_> {
    fn rand(&mut self) -> u32 {
        self.world.next_rand()
    }
    fn apply_outcome(&mut self, outcome: fd::FatalOutcome) -> bool {
        self.world
            .apply_fatal_outcome(self.caster, self.victim, outcome)
    }
}

impl World {
    /// One pass of PROT 0954's body, from the capture band's module seam
    /// ([`Self::run_cast_module_code`]).
    ///
    /// Retail enters the body once a battle frame and scales every drain,
    /// spin, spread and snap by the frame step (`lbu 0x7f(0x1F800314)` at
    /// `0x801F6D9C`, `0x801F7734`, `0x801F777C`, ...), so the body runs on the
    /// tick that opens the pass at the pass's step
    /// ([`fd::FatalDecisionView::step`]) and holds on the rest of its ticks
    /// ([`Self::module_pass`]). Run a tick at a time instead, arm 7's
    /// slowdown spun the wheel by `delta * word / 128` on each tick's
    /// drained word, where retail spins once on the pass's, so the wheel
    /// stopped on another slot above step 1, and every gated arm kept the
    /// pass's unspent drain past the tick it left on.
    pub(in crate::world) fn run_fatal_decision(&mut self, entry: u32) -> CastModuleCodeRun {
        if self.casting.module_pass_repeat {
            // A press on a tick the body does not run on waits for the next
            // pass, as a press inside a retail frame waits for its read.
            let cross = legaia_engine_system::input::PadButton::Cross;
            self.casting.fatal_decision_confirm |= self.input.just_pressed(cross);
            return CastModuleCodeRun {
                prot_entry: entry,
                phase: self.casting.module_phase,
                ctx_278: self.casting.module_ctx_278,
                busy: true,
                tick_ported: true,
                ..Default::default()
            };
        }
        let caster = self.battle_ctx.active_actor;
        let victim = self
            .actors
            .get(usize::from(caster))
            .map(|a| a.battle.active_target)
            .unwrap_or(0);
        let mut ctx = self.cast_module_ctx();
        let mut st = self.casting.fatal_decision.unwrap_or_default();
        let mut view = self.fatal_decision_view(caster, victim);
        view.confirm |= std::mem::take(&mut self.casting.fatal_decision_confirm);
        let pass = {
            let mut host = Host {
                world: self,
                caster,
                victim,
            };
            fd::fatal_decision_tick(&mut st, &mut ctx, &view, &mut host)
        };
        // The epilogue every arm leaves through (`0x801F8530..0x801F859C`):
        // the wheel's tick, each time the angle crosses a slot boundary -
        // `FUN_8004FE5C(0xFD, ctx[+0x13])` when the remainder rose.
        let rem = st.wheel_tick_rem(fd::WHEEL_TICK_SPAN);
        if st.tick_rem < rem {
            let category = self.retail_actor_category(caster);
            self.route_battle_cue(fd::WHEEL_TICK_CUE, category);
        }
        st.tick_rem = rem;
        self.casting.module_cam.countdown.0 = st.countdown;
        self.casting.fatal_decision = Some(st);
        self.apply_fatal_pass(&pass, caster, victim, ctx.party_count);
        self.casting.module_phase = ctx.phase;
        self.casting.module_ctx_278 = ctx.ctx_278;
        CastModuleCodeRun {
            prot_entry: entry,
            phase: ctx.phase,
            ctx_278: ctx.ctx_278,
            busy: !pass.done,
            tick_ported: true,
            camera_shot: pass.shot,
            camera_end_frame: pass.end_frame,
            ..Default::default()
        }
    }

    /// What the body reads off the battle this tick.
    fn fatal_decision_view(&self, caster: u8, victim: u8) -> fd::FatalDecisionView {
        let seats = self.module_cam_seats(caster, victim);
        let v = self.actors.get(usize::from(victim));
        fd::FatalDecisionView {
            caster: seats.caster,
            victim: seats.victim,
            // `+0x3E` is the display height - the live `+0x36` raised by the
            // pose centroid - not the live Y.
            victim_seat_y: self
                .battle_display_trio(usize::from(victim))
                .map_or(seats.victim.y, |d| d[1] as i16),
            victim_radius: self.battle_body_radius(victim),
            depth: seats.depth_raw as i16,
            caster_monster: seats.caster_monster,
            victim_is_party: victim < self.party.party_count,
            // `_DAT_8007B874 | _DAT_8007B938` against the confirm mask
            // (`0x801F76C4..0x801F76E0`): a confirm held across the pad
            // pump's 32-vsync window stops the wheel as a press does.
            confirm: {
                let cross = legaia_engine_system::input::PadButton::Cross;
                self.input.just_pressed(cross)
                    || self.input.retail_pad().held_32 as u16 & cross.mask() != 0
            },
            victim_status: self.raw_status_word(victim),
            victim_hp: v.map_or(0, |a| a.battle.hp),
            // `+0x1D9`: a reaction plays on its own channel, and a downed
            // seat's clip `8` is its Defeat pose here.
            victim_playing: match v {
                Some(a)
                    if a.battle.hp == 0 && self.chain_seat_settled(usize::from(victim), false) =>
                {
                    fd::PARTY_DOWN_CLIP
                }
                Some(a) => match a.battle_reaction {
                    Some(tag) => a.battle_reaction_entry.unwrap_or(tag.max(1)),
                    None => a.battle.current_anim,
                },
                None => 0,
            },
            victim_tint: v.map_or(0, |a| a.battle.render_color),
            step: if self.toggles.battle_sm_frame_cadence {
                self.module_frame_step()
            } else {
                1
            },
        }
    }

    /// `*(actor[+0x22C]) + 0x58`: [`PARTY_BODY_RADIUS`] on a party seat, the
    /// record size class `<< 5` on a monster's.
    pub(crate) fn battle_body_radius(&self, slot: u8) -> i16 {
        if let Some(r) = self
            .actors
            .get(usize::from(slot))
            .and_then(|a| a.battle.render_radius)
        {
            return r;
        }
        match self
            .actors
            .get(usize::from(slot))
            .and_then(|a| a.battle_monster_id)
        {
            Some(id) => self
                .tables
                .monster_catalog
                .get(id)
                .map_or(0, |d| i16::from(d.size_class) << 5),
            None if usize::from(slot) < usize::from(self.party.party_count) => {
                self.battle_separation_radius(usize::from(slot))
            }
            None => PARTY_BODY_RADIUS,
        }
    }

    #[cfg(test)]
    pub(in crate::world) fn fatal_decision_text_for_test(&self, va: u32) -> Option<String> {
        self.casting.fatal_decision_text(va)
    }

    /// Put `text` in the message bar under the acting seat. The raise is a
    /// mode-`0` call (`li a0,0x5b` / `move a1,zero` / `jal 0x801D8DE8` at
    /// `0x801F7564..0x801F7598`), so the bar spawns at seat A and glides up
    /// to seat B like every other module line.
    fn raise_fatal_message(&mut self, text: Option<String>) {
        if let Some(text) = text {
            self.battle.steal_caption = Some(legaia_engine_battle::battle_steal::StealCaption {
                text,
                owner: self.battle_ctx.active_actor,
                subject: None,
            });
            self.battle.message_bar_glide = Some(
                legaia_engine_battle_vm::battle_commit_log::LogLaunch::new(false),
            );
        }
    }

    /// Send the stop prompt back down: arm 6's exit calls the spawner with
    /// mode `1` (`li a0,0x5b` at `0x801F7704`, `jal 0x801D8DE8` /
    /// `li a1,0x1` at `0x801F7708..0x801F770C`, party victims only), which
    /// spawns the bar at seat B and glides it to seat A, under the display's
    /// last rows. The line stays on the bar while it sinks.
    fn lower_fatal_message(&mut self) {
        if self.battle.steal_caption.is_some() {
            self.battle.message_bar_glide = Some(
                legaia_engine_battle_vm::battle_commit_log::LogLaunch::new(true),
            );
        }
    }

    /// Carry one pass's stores out onto the battle.
    fn apply_fatal_pass(
        &mut self,
        p: &fd::FatalDecisionPass,
        caster: u8,
        victim: u8,
        party_count: u8,
    ) {
        if p.hide_all {
            // Every party seat, and every monster seat still standing
            // (`0x801F6C98..0x801F6D40`).
            let monsters = usize::from(self.party.party_count);
            for (i, a) in self.actors.iter_mut().enumerate().take(BATTLE_TABLE_SLOTS) {
                let party = i < usize::from(party_count);
                if party || (i >= monsters && a.battle.hp != 0 && a.battle_monster_id.is_some()) {
                    a.battle.render_color = 0;
                    a.battle.render_flag = fd::HIDDEN_RENDER_FLAG;
                }
            }
        }
        if p.halve_rates || p.restore_rates {
            for slot in [caster, victim] {
                if let Some(a) = self.actors.get_mut(usize::from(slot)) {
                    let r = a.battle.anim_rate.get();
                    a.battle.anim_rate =
                        legaia_engine_battle_vm::battle_anim_rate::AnimRate(if p.halve_rates {
                            r >> 1
                        } else {
                            r << 1
                        });
                }
            }
        }
        // Victim first: arm 2 shows the victim and then hides the caster
        // (`0x801F6EE0..0x801F6EF4`), so a cast on the caster's own seat
        // leaves it hidden.
        for (slot, render) in [(victim, p.victim_render), (caster, p.caster_render)] {
            if let (Some(r), Some(a)) = (render, self.actors.get_mut(usize::from(slot))) {
                a.battle.render_color = r.tint;
                a.battle.render_flag = r.flag;
            }
        }
        for (slot, facing) in [(caster, p.caster_facing), (victim, p.victim_facing)] {
            if let (Some(f), Some(a)) = (facing, self.actors.get_mut(usize::from(slot))) {
                a.battle.facing_angle = f;
            }
        }
        if !p.spawns.is_empty() {
            self.casting.seat_fatal_records(&p.spawns);
        }
        self.casting.drive_fatal_parts(p);
        if p.flash {
            // The module tick runs inside the battle SM's pass, ahead of the
            // actor walk that steps the new fade.
            self.spawn_battle_pass_fade(&landing_flash(), 1);
        }
        if let Some(id) = p.cue {
            // The open cue is the module's head cue, which the arming seam
            // already raised (`emit_cast_module_voice`).
            if id != fd::OPEN_CUE {
                self.emit_battle_xa_cue(id);
            }
        }
        if p.camera_reset {
            self.battle_ctx.camera_variant = 0;
            if let Some(cam) = self.battle.camera.as_mut() {
                // The pass has drifted the counter already: a recording reads
                // `0` on arm 10's pass and `4` on the next.
                cam.set_action_yaw_base_after_drift(0);
            }
        }
        match p.prompt {
            Some(true) => {
                let text = self.casting.fatal_decision_text(fd::PROMPT_TEXT);
                self.raise_fatal_message(text);
            }
            Some(false) => self.lower_fatal_message(),
            None => {}
        }
        if let Some(o) = p.banner {
            self.casting.fatal_banner = self.casting.fatal_decision_text(o.name_va());
        }
        if p.react {
            self.fatal_victim_reacts(victim);
        }
    }

    /// Arm 11 (`0x801F8390..0x801F8414`), past the Stone test the body made:
    /// the Numb bit cleared (`andi 0xFBFF`), the reaction clip staged - the
    /// knockdown `+0x1F1` when `+0x1F2` is set or the victim is down, else
    /// the flinch `+0x1EF`, or `+0x1F0` when that is zero.
    ///
    /// Staged, not committed: the arm stores the entry in `+0x1DA` and the
    /// commit bit `+0x1DC = 1` (`0x801F83E8..0x801F83F0`), and the victim's
    /// own anim tick commits it (`0x8004BDE0`). The arm's case-8 framing
    /// (`jal 0x801D5854` at `0x801F8438`) runs between the two, so it reads
    /// the clip the victim still plays: a `--watch` on the
    /// `jou_nightmare_forced_fatal_decision` victim holds `+0x1D9 = 0` until
    /// the tick behind the arm, and case 8's live-target arm takes its
    /// idle height (`height[char] - 0x140`, TR y `640`). Committed at once,
    /// the arm read the flinch and sized TR y off the display height
    /// (`-4 * +0x3E`, `745`).
    fn fatal_victim_reacts(&mut self, victim: u8) {
        use legaia_engine_battle_vm::status_effects::StatusKind;
        self.battle.status_effects.cure(victim, StatusKind::Numb);
        let down = match self.actors.get_mut(usize::from(victim)) {
            Some(a) => {
                a.battle.field_flags &=
                    !legaia_engine_battle_vm::status_effects::display_flags::NUMB;
                a.battle.hp == 0
            }
            None => return,
        };
        let Some(map) = self.battle_reaction_map(usize::from(victim)) else {
            return;
        };
        let entry = if map[3] != 0 || down {
            map[2]
        } else if map[0] != 0 {
            map[0]
        } else {
            map[1]
        };
        self.stage_battle_reaction_entry(usize::from(victim), entry, 1);
    }

    /// One outcome on the victim (arm 10's jump table `0x801F6A18`).
    /// Returns whether the reaction arm runs.
    pub(in crate::world) fn apply_fatal_outcome(
        &mut self,
        caster: u8,
        victim: u8,
        outcome: fd::FatalOutcome,
    ) -> bool {
        use fd::FatalOutcome;
        let _ = caster;
        match outcome {
            FatalOutcome::StealItem => return self.fatal_steal(),
            FatalOutcome::GoldTithe => {
                // `0x801F8330`: the gold word `0x8008459C` loses a tenth, and
                // the message bar says so.
                self.party.money = fd::gold_tithe(self.party.money);
                let text = self.casting.fatal_decision_text(fd::GOLD_TEXT);
                self.raise_fatal_message(text);
                self.store_message_bar_element();
                return true;
            }
            _ => {}
        }
        let Some(a) = self.actors.get(usize::from(victim)) else {
            return true;
        };
        let mut stats = self.seat_stats(victim);
        let mut v = fd::FatalVictim {
            hp: a.battle.hp,
            max_hp: a.battle.max_hp,
            mp: a.battle.mp,
            max_mp: a.battle.mp_max,
            hp_bar_delta: a.battle.hp_bar_pending,
            mp_readout: a.battle.last_mp_cost,
            status: self.raw_status_word(victim),
            atk: stats.atk.0,
            atk_base: stats.atk.1,
            udf: stats.udf.0,
            udf_base: stats.udf.1,
            ldf: stats.ldf.0,
            ldf_base: stats.ldf.1,
        };
        let step = fd::apply_outcome_to(&mut v, outcome);
        if let Some(a) = self.actors.get_mut(usize::from(victim)) {
            // The arm adds the change to `+0x10` alone (`0x801F7DF4`,
            // `0x801F7E50`, `0x801F808C`): the displayed `+0x172` stands on
            // the figure before it and counts from there.
            if v.hp_bar_delta != a.battle.hp_bar_pending {
                a.battle.arm_hp_bar();
            }
            a.battle.hp = v.hp;
            a.battle.max_hp = v.max_hp;
            a.battle.mp = v.mp;
            a.battle.mp_max = v.max_mp;
            a.battle.hp_bar_pending = v.hp_bar_delta;
            a.battle.last_mp_cost = v.mp_readout;
            if step.status_cleared {
                a.battle.field_flags = 0;
            }
        }
        stats.atk = (v.atk, v.atk_base);
        stats.udf = (v.udf, v.udf_base);
        stats.ldf = (v.ldf, v.ldf_base);
        self.store_seat_stats(victim, stats);
        if step.status_cleared {
            self.battle.status_effects.cure_all(victim);
            // `0x801F80A0..0x801F8114`: a party victim's full heal reloads its
            // CLUT row (the status-word sync's restore here), re-arms the four
            // latches and expands cue group `2` on its seat with tint
            // `0x808080` and colour word `0xFFFFF`.
            let seats = legaia_engine_battle_vm::battle_slot::SeatMap::new(self.party.party_count);
            if seats.is_party(victim) {
                let mut host = crate::world::vm_hosts::BattleHostImpl { world: self };
                legaia_engine_battle_vm::battle_action::expand_cue_group_on(
                    &mut host,
                    fd::FULL_HEAL_CUE_TINT,
                    fd::FULL_HEAL_CUE_STATE,
                    fd::FULL_HEAL_CUE_GROUP,
                    victim,
                );
            }
        }
        self.install_fatal_status(victim, step.status_set);
        if step.cancels_action {
            self.stone_cancels_queued_action(victim);
        }
        if let Some((amount, restores)) = step.popup {
            self.battle
                .hit_fx
                .push(legaia_engine_battle::battle_events::BattleHitFx {
                    target_slot: victim,
                    amount,
                    is_heal: restores,
                    is_crit: false,
                    // The body's five pushes are bare `FUN_801F44A0` calls
                    // (`0x801F7DEC`, `0x801F7E48`, `0x801F7E94`, `0x801F8084`,
                    // `0x801F813C`): PROT 0954 calls no damage wrapper and
                    // stores no readout flag, so no cluster opens.
                    numeral_only: !restores,
                });
        }
        step.reaction
    }

    /// The status bits an outcome ORs into `+0x16E`, through the typed
    /// tracker the engine's consumers read (the word is its packed form).
    fn install_fatal_status(&mut self, victim: u8, bits: u16) {
        use legaia_engine_battle_vm::status_effects::{StatusKind, display_flags as f};
        for (bit, kind) in [
            (f::VENOM, StatusKind::Venom),
            (f::TOXIC, StatusKind::Toxic),
            (f::STONE, StatusKind::Stone),
            (f::NUMB, StatusKind::Numb),
            (f::CURSE, StatusKind::Curse),
        ] {
            if bits & bit != 0 {
                self.battle.status_effects.apply(victim, kind);
            }
        }
        let limbs: Vec<u8> = (0..3u8)
            .filter(|&l| bits & f::ROT_LIMBS[usize::from(l)] != 0)
            .collect();
        if !limbs.is_empty() {
            self.battle.status_effects.apply(victim, StatusKind::Rot);
            for limb in limbs {
                self.battle.status_effects.set_rot_limb(victim, limb);
            }
        }
    }

    /// The steal outcome (`0x801F8164..0x801F8314`): one `rand()` gate, then
    /// PROT 0941's bag draw over the whole 256-slot array with no floor (up
    /// to `0x400` draws, id / count / price all non-zero). A hit destroys the
    /// item - the thief's cell `0x801C8FE0 + (seat - 3) * 4` is written and
    /// cleared again in the same arm, so a slain caster hands nothing back -
    /// and names it in the message bar; a miss says "no effect" and skips the
    /// reaction arm.
    fn fatal_steal(&mut self) -> bool {
        let bag: Vec<(u8, u8)> = self.party.inventory.slots().to_vec();
        let mut priced = [true; 256];
        if let Some(data) = self.shops.item_shop_data.as_ref() {
            for (id, cell) in priced.iter_mut().enumerate() {
                *cell = data.price(id as u8) != 0;
            }
        }
        let item = legaia_engine_cast::cast_arm_ticks::steal_party_draw(
            &bag,
            None,
            || self.next_rand(),
            |id| priced[usize::from(id)],
        )
        .and_then(|s| bag.get(usize::from(s)).map(|&(id, _)| id));
        self.store_message_bar_element();
        match item {
            Some(id) => {
                let name = self
                    .menu
                    .text
                    .as_ref()
                    .and_then(|t| t.item_name(id))
                    .map(str::to_string)
                    .or_else(|| self.tables.item_catalog.get(id).map(|e| e.name.to_string()))
                    .unwrap_or_default();
                let suffix = self
                    .casting
                    .fatal_decision_text(fd::STOLEN_SUFFIX_TEXT)
                    .unwrap_or_default();
                let _ = self.take_one_from_bag(id);
                self.raise_fatal_message(Some(format!("{name}{suffix}")));
                true
            }
            None => {
                let text = self.casting.fatal_decision_text(fd::NO_EFFECT_TEXT);
                self.raise_fatal_message(text);
                false
            }
        }
    }
}

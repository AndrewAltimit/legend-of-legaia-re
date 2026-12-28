//! What an in-flight capture seeds the engine with: the cast in flight, the
//! ground positions and their drift, status words, defeat lanes, facings and
//! the phase gate to stop on.

use super::*;

impl RetailBattle {
    /// The in-flight cast this capture holds, when the engine can replay it:
    /// a party seat running the summon band (`0x32..=0x36`) on a spell id.
    pub fn inflight_cast(
        &self,
    ) -> Option<legaia_engine_battle_loop::battle_state::InflightCastSeed> {
        // The summon band itself, or the Done band a cast hands on to
        // (`0x37` / `0x38` then `0x50..=0x52`) while the caster still holds
        // the frame with its category `2` queued.
        let in_band = (0x32..=0x36).contains(&self.action_state)
            || (matches!(self.action_state, 0x37 | 0x38 | 0x50..=0x52)
                && self.queued_category == 2);
        (in_band
            && self.flow == 0xFF
            && self.active_actor < self.party_count
            && self.queued_action
                >= legaia_engine_battle_vm::battle_action::SPELL_TRIGGER_SUMMON_MIN_ID)
            .then(
                || legaia_engine_battle_loop::battle_state::InflightCastSeed {
                    caster: self.active_actor,
                    spell_id: self.queued_action,
                    target: self.target_code,
                    ground: self.inflight_ground(),
                    idle: self.inflight_idle,
                },
            )
    }

    /// [`Self::engine_ground`] with the cast's own history put back where
    /// the capture still holds it.
    ///
    /// PROT 0904 (Theeder) seats its creature on arm 4, half a unit short of
    /// the victim along the caster's line, facing the victim
    /// (`legaia_engine_cast::seru_magic_ticks::theeder_seat_placement`), and
    /// no later arm moves it. The sweep then knocks the victims back, so a
    /// capture past the sweep holds the victim where the beam left it, and a
    /// replay seeded there seats the creature, and every shot that frames it,
    /// off retail's (`theeder_summon_value_rows_parked`: the creature at
    /// `(699, -768)`, the replay's at `(362, -484)`). The position ring is
    /// too short to reach back to the hit; the creature's seat is not: the
    /// victim stood half a unit along the seat's facing from it. That point
    /// replaces the ground of the monster standing nearest it.
    ///
    /// The seat names one victim; the sweep knocks back the whole row. A
    /// capture with an earlier state of the same cast
    /// ([`Self::cast_ground`]) takes every combatant's ground from it
    /// instead, ahead of every hit.
    pub fn inflight_ground(
        &self,
    ) -> [Option<[i16; 2]>; legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS] {
        if let Some(ground) = &self.cast_ground {
            return self.engine_keyed(ground);
        }
        let mut out = self.engine_ground();
        if let Some((slot, at)) = self.theeder_victim_ground()
            && let Some(o) = out.get_mut(slot)
        {
            *o = Some(at);
        }
        out
    }

    /// The summon seat the capture's creature holds, for a Theeder cast past
    /// arm 4 (`BattleState::summon_seat_seed`): pool slot 7's live pair and
    /// facing. The arm-4 seat reads the caster's ground at that pass too,
    /// which the capture no longer holds, so the seat itself is seeded.
    pub fn summon_seat_seed(&self) -> Option<(i16, i16, u16)> {
        const SEAT_SLOT: usize = 7;
        self.theeder_victim_ground()?;
        let [x, z] = self.ground.get(SEAT_SLOT).copied().flatten()?;
        Some((x, z, self.facing.get(SEAT_SLOT).copied().flatten()?))
    }

    /// The Theeder victim's arm-4 ground, read back through the creature's
    /// seat (pool slot 7's `+0x34` / `+0x38` and facing `+0x46`), as
    /// `(engine slot, [x, z])`. `None` outside a Theeder cast past arm 4.
    fn theeder_victim_ground(&self) -> Option<(usize, [i16; 2])> {
        const THEEDER: u8 = 0x82;
        const SEAT_SLOT: usize = 7;
        // The module phase `ctx[+0x279]` is the module's only in `0x35` /
        // `0x36` (as [`Self::phase_gate`] reads it); ahead of the band it
        // holds whatever the last cast left there.
        if self.queued_action != THEEDER
            || !(0x35..=0x36).contains(&self.action_state)
            || self.module_phase <= legaia_engine_cast::seru_magic_ticks::THEEDER_RISE_ARM
        {
            return None;
        }
        let [sx, sz] = self.ground.get(SEAT_SLOT).copied().flatten()?;
        let facing = self.facing.get(SEAT_SLOT).copied().flatten()?;
        let (s, c) = legaia_engine_system::trig::trig12(facing);
        let at = [sx.wrapping_add(s / 2), sz.wrapping_add(c / 2)];
        let dist = |g: [i16; 2]| {
            let (dx, dz) = (
                i32::from(g[0]) - i32::from(at[0]),
                i32::from(g[1]) - i32::from(at[1]),
            );
            dx * dx + dz * dz
        };
        let m = (0..usize::from(self.monster_count))
            .filter_map(|m| Some((m, self.ground.get(3 + m).copied().flatten()?)))
            .min_by_key(|&(_, g)| dist(g))?
            .0;
        Some((usize::from(self.party_count) + m, at))
    }

    /// [`Self::ground`] re-keyed to engine battle slots: the party keeps its
    /// seats, monster pool slot `3 + m` is engine slot `party_count + m`.
    pub fn engine_ground(
        &self,
    ) -> [Option<[i16; 2]>; legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS] {
        self.engine_keyed(&self.ground)
    }

    /// A pool-slot-keyed ground list (as [`Self::ground`]) re-keyed to
    /// engine battle slots.
    fn engine_keyed(
        &self,
        ground: &[Option<[i16; 2]>],
    ) -> [Option<[i16; 2]>; legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS] {
        let mut out = [None; legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS];
        let pc = usize::from(self.party_count);
        for (s, o) in out.iter_mut().enumerate().take(pc) {
            *o = ground.get(s).copied().flatten();
        }
        for m in 0..usize::from(self.monster_count) {
            if let Some(o) = out.get_mut(pc + m) {
                *o = ground.get(3 + m).copied().flatten();
            }
        }
        out
    }

    /// The capture's empty party seats, as [`BarSeed`]s on
    /// [`legaia_engine_capture::bar_seeds::EMPTY_SEAT_SLOT_BASE`]-based
    /// slots: pool slots `party_count..3`, each with its struct's live pair.
    ///
    /// Retail keeps a struct behind an empty party seat, and the round-start
    /// and action-seed recentres box it with the combatants, so a capture's
    /// formation is centred with those seats where they stand; seeded on
    /// the origin instead, the replayed seed recentre would move the fight
    /// off the capture's ground. None on an opening capture, whose seats are
    /// still on the origin.
    pub fn empty_seat_seeds(&self) -> Vec<BarSeed> {
        if self.seed_plan() == SeedPlan::Opening {
            return Vec::new();
        }
        (usize::from(self.party_count.clamp(1, 3))..3)
            .filter_map(|r| {
                let ground = self.ground.get(r).copied().flatten()?;
                Some(BarSeed {
                    slot: legaia_engine_capture::bar_seeds::EMPTY_SEAT_SLOT_BASE + r as u8,
                    hp: 0,
                    mp: 0,
                    hp_max: None,
                    mp_max: None,
                    ground: Some(ground),
                    facing: None,
                    defeat_lanes: None,
                    status: 0,
                    init_key: None,
                    decided_strike: None,
                    heal_latch: false,
                    gauge: None,
                    split_name: Default::default(),
                })
            })
            .collect()
    }

    /// The ground pairs the seed puts on its first battle tick, by engine
    /// slot ([`BarSeed::ground`]).
    ///
    /// Retail walks nobody home after an action
    /// (`docs/subsystems/battle-action.md`, "Where an action leaves its
    /// combatants"), so a capture of a running fight stands its combatants
    /// wherever earlier rounds left them - a monster that struck earlier
    /// casts from beside the party - and every case that frames an actor
    /// (case 6 on a caster, case 0 on a member, case 9's formation box)
    /// frames that ground. A fresh entry's authored seats frame it elsewhere.
    /// The replayed cast carries the same pairs at its dispatch
    /// ([`Self::inflight_cast`]).
    ///
    /// Not placed on an opening capture, which is sampled at the flip before
    /// any round ran. The acting seat is placed too, even on a captured
    /// Attack whose `+0x34` / `+0x38` is a point on the walk the drive is
    /// about to replay: the walk ends at the target whatever it starts from,
    /// and leaving that seat home measured worse over the corpus.
    ///
    /// Where the capture's position ring still holds a party attacker's walk,
    /// the seat stands on the walk's start instead
    /// ([`Self::approach_start`]). The walk's end is the arrival pass, which
    /// state `0x14`'s range poll never sees: seated there, the replay found
    /// the attacker in reach, skipped the approach and opened the strike loop
    /// two battle frames early (`battle_rikuroa_party_vahn_chain_open`: Vahn
    /// walked from `(-206, -384)`, two root-motion steps to `(-128, -237)`, and
    /// the strike loop's first commit stepped him back to `(-128, -258)`).
    pub fn seeded_ground(
        &self,
    ) -> [Option<[i16; 2]>; legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS] {
        if self.seed_plan() == SeedPlan::Opening {
            return [None; legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS];
        }
        let mut out = self.engine_ground();
        if let Some(start) = self.approach_start
            && self.active_actor < self.party_count
            && let Some(o) = out.get_mut(usize::from(self.active_actor))
        {
            *o = Some(start.ground);
        }
        out
    }
}

/// How [`RetailBattle::undrift`] moves the acting seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndriftActing {
    /// With its **target's** drift, when it walked at all: the pair keeps
    /// the first run's geometry (`battle_melee_hit_spark`'s Vahn stays on
    /// his side of the monster, at the same distance) and lands on retail's
    /// ground. A seat that did not walk (a caster) stays put.
    WithTarget,
    /// Back by its **own** drift, like every other combatant: the seat whose
    /// replayed travel is not its target's push (`rim_elm_gimard_seru_capture_*`'s
    /// Vahn ends a swing `108` units off the pair his target's drift names).
    Own,
}

impl UndriftActing {
    pub const ALL: [Self; 2] = [Self::WithTarget, Self::Own];

    /// How many times the rule is re-run on its own latest drift. The
    /// target's-drift rule is one step by construction (its acting seat is
    /// not placed by its own travel); the own-drift rule is a fixed-point
    /// iteration.
    pub const fn rounds(self) -> usize {
        match self {
            Self::WithTarget => 1,
            Self::Own => 4,
        }
    }
}

impl RetailBattle {
    /// This in-flight cast capture with each bystander's idle loop wound back
    /// to where it stood at the dispatch: the capture's cursor less the
    /// advance the engine's own replay measured for that slot between the
    /// dispatch and the phase (`EngineBattle::idle_advance`). `None` when no
    /// slot has both. The caster is left alone - its clip at the dispatch is
    /// the cast's own.
    ///
    /// The separation pass `FUN_80050BB8` measures **body** pairs
    /// (`+0x3C..+0x40`, the live pair plus the pose centroid) every battle
    /// frame (`FUN_80046A20` `jal 0x80051078` straight after the action SM),
    /// so where a bystander's idle sway stands decides whether a pair comes
    /// within `(r_a + r_b) / 6` during the cast. A capture's live pairs are
    /// retail's after any push its own frames dealt; a replay whose sway
    /// runs at another phase pushes where retail did not
    /// (`theeder_summon_mid_cast`: the third Gilium's replayed sway stood its
    /// body some `45` units nearer Vahn than retail's, under the `224`
    /// threshold, and both were pushed `16` units apart).
    ///
    /// A capture past the cast's hits holds its victims on their reactions,
    /// with no idle cursor left to wind back. Where it names an earlier
    /// state of the same cast ([`Self::cast_idle`]) every loop is wound back
    /// from that state's cursors instead, by the advance the replay made as
    /// far as that state's phase (`source_advance`): the push that carries
    /// PROT 0904's latched victim before its hit is the caster's and the
    /// victim's bodies parting, and the heading the hit stores is the
    /// bearing from where that push left it
    /// (`theeder_summon_value_rows_rising`).
    pub fn with_inflight_idle(
        &self,
        advance: &[Option<u32>; legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS],
        source_advance: &[Option<u32>;
             legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS],
    ) -> Option<Self> {
        self.inflight_cast()?;
        let pc = usize::from(self.party_count.clamp(1, 3));
        let caster = usize::from(engine_seat(self.active_actor, self.party_count));
        let mut out = self.clone();
        let mut any = false;
        let (cursors, advance) = match self.cast_idle.as_ref() {
            Some((_, c)) if source_advance.iter().any(Option::is_some) => (c, source_advance),
            _ => (&self.clip_cursors, advance),
        };
        for &(pool, clip, cursor) in cursors {
            let pool = usize::from(pool);
            let slot = if pool < 3 {
                if pool >= pc {
                    continue;
                }
                pool
            } else {
                let m = pool - 3;
                if m >= usize::from(self.monster_count) {
                    continue;
                }
                pc + m
            };
            if clip != 0 || slot == caster {
                continue;
            }
            let Some(Some(adv)) = advance.get(slot) else {
                continue;
            };
            if let Some(o) = out.inflight_idle.get_mut(slot) {
                *o = Some(cursor - *adv as i32);
                any = true;
            }
        }
        any.then_some(out)
    }

    /// This capture with every combatant's ground pair moved back by what
    /// the engine's replay of the action moved it
    /// (`EngineBattle::ground_drift`), or `None` when nothing moved enough
    /// to matter ([`UNDRIFT_MIN`]).
    ///
    /// A capture inside an action holds its combatants where the action had
    /// **already** moved them - the knockback a strike landed, a target
    /// shoved back by a hit - and the seed places them there before the
    /// drive replays that same action from its start, so every push lands a
    /// second time (`battle_gimard_tail_fire_a`: Vahn ends 129 units behind
    /// his captured pair, and the framing that follows him loses Gimard off
    /// the edge). No word in the capture holds the pre-action ground, but
    /// the engine's own replay measures the push: seeding
    /// `captured - drift` stands each combatant on retail's pair at the
    /// phase.
    ///
    /// The acting seat is the exception. Its own drift is its approach,
    /// which ends at its target from wherever it starts, and the direction
    /// it walks in is the heading every framing case subtracts - so taking
    /// the walk off its start turns the shot. `acting` picks its rule
    /// ([`UndriftActing`]); the caller tries both and keeps the run that
    /// lands nearer retail's ground.
    pub fn undrift(
        &self,
        drift: &[Option<[i32; 2]>; legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS],
        acting_rule: UndriftActing,
    ) -> Option<Self> {
        // Past the end signal the sequencer poses the winners, and a win
        // pose's own travel is not a push the capture holds twice.
        if self.span_gate.is_end() {
            return None;
        }
        let pc = usize::from(self.party_count);
        let significant =
            |d: Option<[i32; 2]>| d.filter(|[dx, dz]| dx.abs().max(dz.abs()) >= UNDRIFT_MIN);
        let acting = usize::from(engine_seat(self.active_actor, self.party_count));
        let target = (self.target_code < 8)
            .then(|| usize::from(engine_seat(self.target_code, self.party_count)));
        let measured = *drift;
        let mut drift = measured;
        if let Some(own) = drift.get_mut(acting) {
            let target_drift = target
                .filter(|&t| t != acting)
                .and_then(|t| measured.get(t).copied().flatten());
            *own = match acting_rule {
                UndriftActing::WithTarget => {
                    significant(*own).and_then(|_| significant(target_drift))
                }
                UndriftActing::Own => significant(*own),
            };
        }
        let mut out = self.clone();
        let mut moved = false;
        for (slot, d) in drift.iter().enumerate() {
            let Some([dx, dz]) = significant(*d) else {
                continue;
            };
            let pool = if slot < pc { slot } else { 3 + (slot - pc) };
            let Some(Some([x, z])) = out.ground.get_mut(pool) else {
                continue;
            };
            let clamp = |v: i32| v.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
            *x = clamp(i32::from(*x) - dx);
            *z = clamp(i32::from(*z) - dz);
            moved = true;
        }
        moved.then_some(out)
    }

    /// [`Self::status`] re-keyed to engine battle slots.
    pub fn engine_status(
        &self,
    ) -> [Option<u16>; legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS] {
        let mut out = [None; legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS];
        let pc = usize::from(self.party_count);
        for (s, o) in out.iter_mut().enumerate() {
            let pool = if s < pc { s } else { 3 + (s - pc) };
            *o = self.status.get(pool).copied().flatten();
        }
        out
    }

    /// Per engine battle slot, whether the combatant had already acted in
    /// the round a pad-driven **party action** capture was taken in: alive,
    /// not the acting seat, and its initiative key [`Self::init_keys`] spent.
    ///
    /// The drive replays the capture's round from its prompt. Left with a
    /// key, such a combatant acts a second time before the capture's seat
    /// does: it walks off the ground the seed stood it on, and it swings at
    /// a party the capture holds already hurt by its first swing.
    /// `player_steal_skeleton_banner`'s lone Vahn stands on `17` HP behind
    /// two skeletons whose keys are spent - replayed, they kill him on all
    /// but one of the streams, and on that one the second skeleton walks
    /// `740` units before he moves.
    ///
    /// A victim the seed revives for the replayed kill
    /// ([`Self::action_victims`]) keeps its key, though the capture reads it
    /// spent as well: sat out, the two `rim_elm_gimard_seru_capture_*` drives
    /// frame Vahn's last swing some fifty yaw units further off retail's.
    ///
    /// A capture of a **monster's** action keeps every key: its drive plays
    /// the party's turns on purpose (the Spirit commits that keep a caster
    /// standing), and with the party sat out the three parked-Gaza frames
    /// measured worse (`image` `.718` to `.551` on the first).
    pub fn engine_spent_keys(
        &self,
    ) -> [bool; legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS] {
        let mut out = [false; legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS];
        let SeedPlan::Action { seat, .. } = self.seed_plan() else {
            return out;
        };
        if seat >= 3 {
            return out;
        }
        let pc = usize::from(self.party_count);
        let acting = usize::from(engine_seat(self.active_actor, self.party_count));
        let counter = self.counter_capture();
        for (s, o) in out.iter_mut().enumerate() {
            let pool = if s < pc { s } else { 3 + (s - pc) };
            let alive = if s < pc {
                self.party.get(s).copied().flatten()
            } else {
                self.monsters.get(s - pc).copied().flatten()
            }
            .is_some_and(|c| c.hp != 0);
            *o = s != acting
                && alive
                && (counter || self.init_keys.get(pool).copied().flatten() == Some(0));
        }
        out
    }

    /// The strike monster `m` had decided when a menu capture was taken
    /// ([`BarSeed::decided_strike`]). The round's first pick is the highest
    /// key and runs that monster's AI on the spot (`FUN_801DABA4`,
    /// `0x801DAF48`), ahead of the prompt, so only the monster that holds the
    /// highest key alone has one; every other seat's queue is an older
    /// round's.
    pub fn decided_strike_of(
        &self,
        m: usize,
    ) -> Option<(u8, [u8; legaia_engine_capture::bar_seeds::STRIKE_BYTES])> {
        if !matches!(self.seed_plan(), SeedPlan::Menu { .. } | SeedPlan::Prompt) {
            return None;
        }
        let pool = 3 + m;
        let key = self.init_keys.get(pool).copied().flatten()?;
        let leads = key != 0
            && self
                .init_keys
                .iter()
                .enumerate()
                .all(|(s, k)| s == pool || k.is_none_or(|k| k < key));
        let (target, swings) = self.queued_strikes.get(pool).copied().flatten()?;
        // A party target is the same slot on both sides.
        (leads && swings[0] != 0 && target < self.party_count).then_some((target, swings))
    }

    /// Per engine battle slot, the initiative key the seed stands the
    /// combatant on for the replayed round ([`BarSeed::init_key`]).
    ///
    /// A party action capture sits out its spent combatants
    /// ([`Self::engine_spent_keys`]) and keeps the engine's roll for the
    /// rest.
    ///
    /// A capture of a **monster's** action is taken inside the round the
    /// pick `FUN_801DABA4` ordered by its keys, and every key the capture
    /// holds is that round's remainder: `0` for each combatant that already
    /// dispatched (the action SM's `0x0C` stores it, `sh zero,0x16c(s3)` at
    /// `0x801E2CDC`), live for each still to act. The acting monster was
    /// that round's maximum when it was picked (the pick only ever takes
    /// the running maximum, `0x801DACA0..0x801DAD08`), and its own key is
    /// already spent. So the replayed round stands every combatant on its
    /// captured key (a downed one on `0`) and the actor on one above them
    /// all: the spent monsters sit out, the actor acts ahead of everyone
    /// still to act, and the rest follow in retail's order. Under a monster's
    /// cast a spent party member is the exception: it replays its turn first.
    /// The drive commits it Spirit there, which moves no bar, and the turn swings the camera the way
    /// the capture's frame was taken under (sat out, the lone Vahn of the
    /// three `koru_*_mid_cast` captures left the yaw counter some `1650`
    /// units off retail's).
    /// Left to the engine's own roll, a monster that had already struck
    /// (`battle_retona_viguro_lv2_thunder_break_mid_cast`'s seat `4`, whose
    /// hit the captured HP already holds) struck again ahead of the caster,
    /// and live keys above the caster's put `battle_map01_lippian_kiss_of_death_mid_cast`'s
    /// other two monsters ahead of it.
    ///
    /// A counterattack capture keeps the party rule: its drive reaches the
    /// counterer's strike through the member's own turn.
    pub fn engine_init_keys(
        &self,
    ) -> [Option<u16>; legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS] {
        let mut out = [None; legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS];
        let seat = match self.seed_plan() {
            SeedPlan::Action { seat, .. } => seat,
            // The round's keys were rolled ahead of its prompt
            // (`FUN_801DA780`), and the menu spends none: a fight played on
            // from here takes its turns in the capture's order.
            SeedPlan::Menu { .. } | SeedPlan::Prompt => {
                let pc = usize::from(self.party_count);
                let key_at = |s: usize| {
                    let pool = if s < pc { s } else { 3 + (s - pc) };
                    self.init_keys.get(pool).copied().flatten()
                };
                if (0..out.len()).any(|s| key_at(s).is_some_and(|k| k != 0)) {
                    for (s, o) in out.iter_mut().enumerate() {
                        *o = key_at(s);
                    }
                }
                return out;
            }
            _ => return out,
        };
        if seat < 3 {
            for (o, spent) in out.iter_mut().zip(self.engine_spent_keys()) {
                *o = spent.then_some(0);
            }
            return out;
        }
        let pc = usize::from(self.party_count);
        let acting = usize::from(engine_seat(self.active_actor, self.party_count));
        let key_of = |s: usize| {
            let pool = if s < pc { s } else { 3 + (s - pc) };
            let alive = if s < pc {
                self.party.get(s).copied().flatten()
            } else {
                self.monsters.get(s - pc).copied().flatten()
            }
            .is_some_and(|c| c.hp != 0);
            // A combatant the capture holds down - a victim the replay
            // revives for its kill among them - is out of this round.
            if alive {
                self.init_keys.get(pool).copied().flatten()
            } else {
                Some(0)
            }
        };
        // Retail's compare is mixed-sign: a key of `0x8000` or more never
        // wins (`FUN_801DABA4`), so the actor's key stays below it.
        let top = (0..out.len())
            .filter(|&s| s != acting)
            .filter_map(key_of)
            .filter(|&k| k < 0x8000)
            .max()
            .unwrap_or(0);
        let caster = top.saturating_add(1).min(0x7FFE);
        // The drive commits the party Spirit only under a monster's cast
        // (`BattleDrive::Action`); under its strike a member commits Attack,
        // and a replayed swing would land twice.
        let spirit = self.queued_category == 2;
        for (s, o) in out.iter_mut().enumerate() {
            *o = match key_of(s) {
                _ if s == acting => Some(caster),
                // A party member that already acted replays its turn ahead
                // of the actor: the drive commits it Spirit, which moves no
                // bar, and the camera its turn swings is the one retail's
                // frame was taken under.
                Some(0)
                    if spirit
                        && s < pc
                        && self
                            .party
                            .get(s)
                            .copied()
                            .flatten()
                            .is_some_and(|c| c.hp != 0) =>
                {
                    Some(caster + 1)
                }
                k => k,
            };
        }
        out
    }

    /// Whether the capture is a party member's counterattack: its attack
    /// band runs on a party seat while the turn ([`Self::turn_owner`]) is a
    /// monster's. The round has then reached that monster's turn, so every
    /// combatant still holding a live key ranks behind it and had not acted
    /// by the capture either - and the drive reaches the counterer's strike
    /// loop through the member's own turn, not the monster's. Every living
    /// combatant but the counterer sits the replayed round out
    /// ([`Self::engine_spent_keys`]): left with its key, the third monster of
    /// `battle_vahn_tri_somersault_super` (`+0x16C` `235`) walked some `600`
    /// units off the ground retail holds it on before Vahn's turn came up.
    pub fn counter_capture(&self) -> bool {
        self.active_actor < 3 && self.turn_owner >= 3 && (0x14..=0x20).contains(&self.action_state)
    }

    /// Whether the acting seat has committed a strike onto its target this
    /// action: past the approach states, and inside the strike loop `0x1E`
    /// past the first staged swing - a committed swing clip, or a strike
    /// cursor `ctx[+0x15]` beyond the first queue byte. The loop stages one
    /// byte per swing and the swing clip commits at the idle cycle's end
    /// (`player_steal_skeleton_pre`: cursor `1`, clip `0`, the first swing
    /// `0x0F` staged).
    ///
    /// The turn itself rides the swing's **hit**, not its commit: the melee
    /// kernel `FUN_801EC3E4` that stages the reaction and stores the
    /// defender's heading (`0x801EEC34..0x801EECBC`) runs off the anim
    /// tick's hit event (SCUS `0x800478A0`), partway into the clip. So the
    /// action's first swing committed over a target still idling in the RAM
    /// (clip `0`, nothing staged on it) has not turned it yet
    /// (`battle_ropeway_party_gala_flying_knee_mid`: Gala on `0x0E`, cursor
    /// `2`, the Killer Bee idling on the `2592` its own last turn left).
    fn strike_committed(&self) -> bool {
        match self.action_state {
            0x14..=0x19 => false,
            0x1E => {
                let first_swing_unlanded = self.strike_cursor <= 2
                    && self.caster_clip == self.committed_queue[0]
                    && self.target_idle();
                (self.caster_clip != 0 || self.strike_cursor > 1) && !first_swing_unlanded
            }
            _ => true,
        }
    }

    /// The action's target idles in the RAM: its committed clip is `0`.
    fn target_idle(&self) -> bool {
        self.clip_cursors
            .iter()
            .any(|&(slot, clip, _)| slot == self.target_code && clip == 0)
    }

    /// [`Self::defeat_lanes`] re-keyed to engine battle slots.
    pub fn engine_defeat_lanes(
        &self,
    ) -> [Option<u32>; legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS] {
        let mut out = [None; legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS];
        let pc = usize::from(self.party_count);
        for (s, o) in out.iter_mut().enumerate() {
            let pool = if s < pc { s } else { 3 + (s - pc) };
            *o = self.defeat_lanes.get(pool).copied().flatten();
        }
        out
    }

    /// Whether a replay that left the party slots `fallen` lost a member this
    /// capture holds standing. Not asked of a capture past the battle's end,
    /// whose replay runs the kill itself.
    pub fn party_fell(&self, fallen: [bool; 3]) -> bool {
        !self.span_gate.is_end()
            && self
                .party
                .iter()
                .zip(fallen)
                .any(|(r, fell)| fell && r.as_ref().is_some_and(|r| r.hp > 0))
    }

    /// [`Self::facing`] re-keyed to engine battle slots, placed where
    /// [`Self::seeded_ground`] places a ground pair.
    ///
    /// - **Past the end signal**, every placed combatant: the sequencer has
    ///   stopped the action SM, so nothing recomputes a heading before the
    ///   results framing reads it.
    /// - **In a running fight**, only a combatant whose turn the capture holds
    ///   spent ([`Self::engine_spent_keys`]). The drive replays the round, and
    ///   the replayed turns set the headings of everyone who acts in it; a
    ///   spent combatant sits that round out, so the heading its own earlier
    ///   action left it on is one nothing in the replay restores. Seeding
    ///   every combatant's heading moved the corpus both ways (camera up on
    ///   most, frames down on more than rose).
    /// - **A downed party member** (HP `0`): it sits out every replayed
    ///   round too.
    /// - **The action's target** only before the attacker's first strike has
    ///   committed. The strike commit turns its defender onto the attacker
    ///   (`0x801EEC34..0x801EECBC`), so after it the captured heading is the
    ///   action's own output, which the replay produces itself
    ///   (`rim_elm_gimard_victory`'s Gimard, struck twice). Before it, the
    ///   target's heading is what its own earlier turn left, and it moves the
    ///   approach: the body pair the range law `FUN_8004E2F0` measures is the
    ///   live pair plus the facing-rotated pose centroid, so the attacker
    ///   stops a walk step sooner or later, and the post-strike framing aims
    ///   at the pair (`player_steal_skeleton_pre`: the skeleton at `0x900`).
    pub fn seeded_facing(
        &self,
    ) -> [Option<u16>; legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS] {
        let mut out = [None; legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS];
        let end = self.span_gate.is_end();
        let mut spent = self.engine_spent_keys();
        if self.target_code < 8
            && self.strike_committed()
            && let Some(t) =
                spent.get_mut(usize::from(engine_seat(self.target_code, self.party_count)))
        {
            *t = false;
        }
        // The acting seat itself, on a capture taken before the attack band's
        // first face store (state `0x14` recomputes `+0x46` from the target
        // bearing, `0x801E3078..0x801E3088`): its heading is the one its
        // last turn left, which the replayed prompt does not restore, and the
        // seed's case-6 arm subtracts it (`super_queue_replace_*`: `34`).
        // The camera frames the seed's pass on both SM cadences
        // (`World::battle_camera_state`), so the heading reaches the frame
        // on either.
        // A Spirit turn (category `4`) never writes it at all: the band
        // `0x46..=0x48` and its Done tail keep the heading the seat's last
        // turn left (`nivora_duel_pre_megaton_press`'s Gala at `3980`, which
        // the Done band's case 6 subtracts from the yaw counter).
        let spirit_turn = self.queued_category == 4
            && (self.action_state == 0x0C
                || (0x46..=0x48).contains(&self.action_state)
                || (0x50..=0x52).contains(&self.action_state));
        if matches!(self.seed_plan(), SeedPlan::Action { .. })
            && (self.action_state <= 0x14 || spirit_turn)
            && let Some(a) = spent.get_mut(usize::from(engine_seat(
                self.active_actor,
                self.party_count,
            )))
        {
            *a = true;
        }
        // A replayed cast is dispatched at the fight's first prompt, so no
        // earlier round runs in the replay, and a heading the cast does not
        // write is one nothing restores (`theeder_summon_mid_cast`'s third
        // monster, turned to `2255`, swings its blade out of the close-up).
        // The cast writes the caster's alone (its own `0x28` recomputes it
        // from the target bearing, `0x801E4334..0x801E43A4`), so the
        // caster's stays the replay's. A target keeps the heading its own
        // last turn left until the cast reaches it, so one still idling in
        // the RAM takes the capture's (`flute_lippian_midcast`'s Gobu Gobu,
        // left on `2138` by its own strike at Vahn, where a fresh seat
        // stands on `2048`); one the cast has put on a reaction clip stays
        // the replay's.
        // A monster's cast on itself: the cast begin skips the facing store for
        // a self target (`beq v0,t2` at `0x801E4350`), so the caster's heading
        // is the one its last turn left, and a module frames from it
        // (`battle_nilboa_neo_grude_power_up_mid_cast`: heading `0`, Power Up's
        // yaw `0x800 - facing`).
        if matches!(self.seed_plan(), SeedPlan::Action { .. })
            && self.active_actor >= 3
            && self.queued_category == 2
            && self.target_code == self.active_actor
            && let Some(a) = spent.get_mut(usize::from(engine_seat(
                self.active_actor,
                self.party_count,
            )))
        {
            *a = true;
        }
        if self.seed_plan() == SeedPlan::Cast {
            let pc = usize::from(self.party_count);
            let caster = usize::from(engine_seat(self.active_actor, self.party_count));
            let target = (self.target_code < 8)
                .then(|| usize::from(engine_seat(self.target_code, self.party_count)));
            for (s, o) in spent.iter_mut().enumerate() {
                let targeted = match self.target_code {
                    8 => s < pc,
                    9 => s >= pc,
                    _ => target == Some(s),
                };
                // A target the cast has not reached still idles in the RAM
                // (clip `0`, as `target_idle` reads a strike's): its heading
                // is its own last turn's. One on a reaction clip may have
                // been turned by the hit, which the replay does itself.
                let pool = if s < pc { s } else { 3 + (s - pc) };
                let idles = self
                    .clip_cursors
                    .iter()
                    .any(|&(slot, clip, _)| usize::from(slot) == pool && clip == 0);
                *o = s != caster && (!targeted || idles);
            }
            // A cast whose target resolves to its own caster writes no
            // heading either: the cast begin rewrites a side's group code to
            // the side's lone survivor (`8` to `ctx[+0x24A] - 1` at
            // `0x801E431C`, `9` to `ctx[+0x24B]` at `0x801E42D0`) and then
            // skips the facing store for a self target (`beq v0,t2` at
            // `0x801E4350`). The caster keeps the heading its last turn left
            // (`evolved_0x91_midcast`: Holy Eyes from a lone Vahn, heading
            // `34`, which the module's framing subtracts).
            let alive =
                |side: &[Option<Combatant>]| side.iter().flatten().filter(|c| c.hp > 0).count();
            let self_target = self.target_code == self.active_actor
                || (self.target_code == 8 && self.active_actor < 3 && alive(&self.party) == 1)
                || (self.target_code == 9 && self.active_actor >= 3 && alive(&self.monsters) == 1);
            if self_target && let Some(o) = spent.get_mut(caster) {
                *o = true;
            }
        }
        let ground = self.seeded_ground();
        let pc = usize::from(self.party_count);
        for (s, o) in out.iter_mut().enumerate() {
            // A downed party member sits out every replayed round as a spent
            // one does, so the heading its fall left it on is one nothing
            // restores - and its kneel is drawn along it
            // (`zora_glare_petrify_post`'s Noa at `3723`).
            let downed = s < pc
                && self
                    .party
                    .get(s)
                    .and_then(Option::as_ref)
                    .is_some_and(|c| c.hp == 0);
            // Ahead of the seed pass nothing writes a heading before the
            // frame, and the replay's rounds are not the capture's: the
            // member whose turn the framing shows faces where retail's does.
            // At the round prompt and the command menus the replay has run no
            // round at all, so every heading is one an earlier turn left
            // (`battle_menu_rugi_barra_retail`: Vahn `3929`, Gala `419`).
            let settled = self.prior_framing.is_some()
                || matches!(self.seed_plan(), SeedPlan::Prompt | SeedPlan::Menu { .. });
            if ground[s].is_none() || !(end || spent[s] || downed || settled) {
                continue;
            }
            let pool = if s < pc { s } else { 3 + (s - pc) };
            *o = self.facing.get(pool).copied().flatten();
        }
        out
    }

    /// The phase the capture's **displayed frame** sits at: [`Self::phase_gate`]
    /// with the flash's age taken back by [`Self::display_lag`]. The RAM
    /// channels are sampled on the RAM's phase; the image is the frame the
    /// display was scanning out, two game frames older.
    pub fn display_phase_gate(&self) -> Option<PhaseGate> {
        let mut g = self.phase_gate()?;
        // The displayed frame is the pass that entered the state.
        if self.display_lag > 0 {
            g.camera_pass = false;
        }
        // A band no older than the display's lag is at most opening on screen:
        // the frame is the white the band opens on, whatever arm the module
        // has run to since (`jedo_summon_mid_cast`, two vsyncs in, its screen
        // full white).
        if g.action_state == 0x35
            && g.fade
                .is_some_and(|f| !f.to_white && f.age <= self.display_lag)
        {
            g.module_phase = None;
            g.sideband_wait = false;
        }
        if let Some(f) = g.fade.as_mut() {
            // Two passes, on the band's own steps where the ring names them:
            // `horn_summon_mid_cast`'s bodies read `7` vsyncs, an age between
            // two of its passes, and the screen shows the pass `6` back.
            let lag = last_two_band_steps(g.band_steps).unwrap_or(self.display_lag);
            f.age = f.age.saturating_sub(lag);
        }
        // The band's word places the displayed pass. The RAM's is left to the
        // fade: a state can stand with its word drained and its camera not yet
        // stepped (`horn_summon_mid_cast`, camera `.995` on the word). An arm
        // that waits on the drive is placed by the arm.
        if !g.sideband_wait
            && let Some(lag) = last_two_band_steps(g.band_steps)
        {
            g.band_word = Some(self.band_word.saturating_add(lag as i16).min(0x78));
        }
        for a in [g.cam_accum.as_mut(), g.accum_align.as_mut()]
            .into_iter()
            .flatten()
        {
            *a = a.saturating_sub(u32::from(self.display_lag) * 8);
        }
        if let Some(d) = g.done_hold.as_mut() {
            // The countdown drains by the frame step a frame; the displayed
            // frame is that many vsyncs older, so its countdown was higher.
            *d = d.saturating_add(self.display_lag as i16);
        }
        if let Some(c) = g.module_countdown.as_mut() {
            // The countdown drains `scalar` a vsync; the displayed frame's
            // word was that much higher.
            *c += i32::from(self.display_lag)
                * legaia_engine_cast::cast_module_camera::MODULE_DRAIN_PER_TICK;
        }
        if let Some(r) = g.trail_count.as_mut() {
            // The retract drops the count by one a pass, so the displayed
            // frame, two passes older, drew two more fan entries
            // (`theeder_summon_value_rows_rising`: RAM count `8`, the frame on
            // screen the pass at `10`, its value rows still gliding in).
            *r = r
                .saturating_add(DISPLAY_LAG_PASSES as u8)
                .min(legaia_engine_cast::seru_magic_ticks::THEEDER_TRAIL_CAP as u8);
        }
        if let Some(y) = g.walk_yaw.as_mut() {
            // `6 * scalar` a vsync, taken back no further than the seat.
            //
            // A replay on retail's battle-frame cadence swings the base and
            // walks the creature a pass at a time, so the displayed frame is
            // the two passes back on their own steps: Burning Attack's
            // history is clamped, its passes ran step `4`
            // ([`display_pass_steps`]), and taken back eight vsyncs the
            // creature stands on its cloud (`gimard_burning_attack` `.783`
            // to `.846`) where twice the history's step `3` left it short.
            // The per-vsync replay keeps two of the history's step
            // ([`display_lag_vsyncs`]).
            let lag = if legaia_engine_session::native::battle_frame_cadence_on() {
                self.display_pass_lag
            } else {
                self.display_lag
            };
            //
            // The prologue's drift lands in the same word on each of those
            // passes (`0x801E29E4..0x801E2A24`), `5` a step-`4` pass beside
            // the swing's `192`: Burning Attack's RAM reads `1497`, five
            // passes of `197` past the seat, and the frame on screen is the
            // engine's pass at `1103`, where the swing alone took back to
            // `1113` and the gate waited a pass past it (`.742` to `.912`).
            let drift = if legaia_engine_session::native::battle_frame_cadence_on() {
                i32::from(self.display_pass_yaw_drift)
            } else {
                0
            };
            let per_vsync = 6 * legaia_engine_cast::cast_module_camera::MODULE_DRAIN_PER_TICK;
            let back = (i32::from(lag) * per_vsync + drift).min(walk_swing(i32::from(*y)));
            *y = ((i32::from(*y) - back) & 0xFFF) as u16;
        }
        Some(g)
    }

    /// The phase an in-flight capture's engine frame is gated on.
    pub fn phase_gate(&self) -> Option<PhaseGate> {
        self.inflight_cast()?;
        // The player summon block is linear: PROT `903 + (id - 0x81)`.
        let entry = u32::from(self.queued_action).wrapping_sub(0x81) + 903;
        let directed = (0x81..=0xA0).contains(&self.queued_action)
            && legaia_engine_cast::cast_module_camera::module_profile(entry)
                .is_some_and(|p| p.paces_band());
        let module_phase =
            (directed && (0x35..=0x36).contains(&self.action_state)).then_some(self.module_phase);
        // A `0x33` frame before the flash-in is placed by how long the invoke
        // clip has run: the accumulator its commit zeroed.
        let cam_accum = (self.action_state == 0x33
            && self.summon_fade.is_none()
            && self.caster_clip == SUMMON_INVOKE_CLIP)
            .then_some(self.cam_accum);
        // PROT 0903's walk arm hands the camera to case 6 on the walking
        // creature; its yaw base says how far in the frame is.
        let walk_yaw = (entry == GIMARD_MODULE && module_phase == Some(GIMARD_WALK_ARM))
            .then_some(self.walk_yaw_base);
        let done_hold = match self.span_gate {
            SpanGate::DoneHold { timer } => Some(timer),
            _ => None,
        };
        // PROT 0903's countdown-paced arms: how far into the arm the frame is.
        use legaia_engine_cast::cast_module_camera::{THEEDER_RETRACT_ARM, THEEDER_SETTLE_ARM};
        const THEEDER_MODULE: u32 = 904;
        let module_countdown = if entry == GIMARD_MODULE
            && module_phase.is_some_and(|p| (1..GIMARD_WALK_ARM).contains(&p))
        {
            Some(self.gimard_countdown)
        } else if entry == THEEDER_MODULE && module_phase == Some(THEEDER_SETTLE_ARM) {
            // PROT 0904's arm 14 drains the settle word arm 13 armed.
            Some(self.theeder_settle)
        } else {
            None
        };
        // Its arm 13 holds on the retract's trail count.
        let trail_count = (entry == THEEDER_MODULE && module_phase == Some(THEEDER_RETRACT_ARM))
            .then_some(self.theeder_trail);
        // The close-up's accumulator is a clock of its own - a second one
        // beside the flash's age, and a pass-quantised one in retail - so
        // it is aligned once the gate holds.
        let accum_align = ((0x33..=0x34).contains(&self.action_state)
            && self.caster_clip == SUMMON_INVOKE_CLIP)
            .then_some(self.cam_accum);
        // Its yaw keeps the constant the chase into it left
        // (`PhaseGate::yaw_trail`).
        let yaw_trail = accum_align
            .map(|a| (self.cam_tween.0.yaw as i32 - 2 * a as i32).rem_euclid(4096) as u16);
        // The band's passes on their own steps. A module that has reached its
        // own arms reuses the word, and its fade is no longer the band's.
        let band_steps = (self.action_state == 0x35
            && self.summon_fade.is_some_and(|f| !f.to_white))
        .then(|| {
            let (ring, cursor) = self.cost_ring?;
            let entries: [i16; 16] =
                std::array::from_fn(|i| ring[(usize::from(cursor) + i) & 0xF] as i16);
            summon_band_steps(&entries, self.band_word)
        })
        .flatten()
        .map_or(0, |s| {
            s.iter()
                .enumerate()
                .fold(0, |acc, (i, &v)| acc | u64::from(v) << (4 * i))
        });
        // A frame inside the stream poll's arm is placed by the arm alone.
        // A frame inside a side-band wait is placed by the band's clocks,
        // with the engine's arm held busy until they get there. A frame on
        // the poll arm with the stage already down has passed the poll: its
        // pass stands inside the seek's `CdlSetloc` behind it
        // (`gilium_summon_mid_cast`, stage `0` on arm 1, the drive finishing
        // the selector's seek), which the engine's drive holds on its own.
        let sideband_wait = self.sideband_stage != 0
            && module_phase.is_some_and(|p| {
                legaia_engine_cast::cast_module_camera::sideband_wait_arm(entry) == Some(p)
            });
        let stream_wait = module_phase.is_some_and(|p| {
            legaia_engine_cast::cast_module_camera::stream_poll_arm(entry) == Some(p)
        });
        Some(PhaseGate {
            action_state: self.action_state,
            fade: self.summon_fade,
            module_phase,
            cam_accum,
            walk_yaw,
            done_hold,
            module_countdown,
            trail_count,
            accum_align,
            yaw_trail,
            band_steps,
            // On a stream arm the engine waits out its own drive's read, so the
            // word places the RAM's pass too.
            band_word: (band_steps != 0 && stream_wait).then_some(self.band_word),
            // The summon head's RAM is a pass in (`PhaseGate::steer`).
            camera_pass: self.action_state == SUMMON_INVOKE_STATE,
            stream_wait,
            sideband_wait,
        })
    }
}

/// The vsyncs of the last two passes of [`PhaseGate::band_steps`], `None` where
/// it holds fewer.
fn last_two_band_steps(steps: u64) -> Option<u16> {
    let n = (64 - steps.leading_zeros()).div_ceil(4);
    (n >= 2).then(|| {
        let at = |i: u32| (steps >> (4 * i) & 0xF) as u16;
        at(n - 1) + at(n - 2)
    })
}

#[cfg(test)]
mod band_lag_tests {
    use super::last_two_band_steps;

    #[test]
    fn the_display_stands_two_band_passes_back() {
        assert_eq!(last_two_band_steps(0x333_3333_2221), Some(6));
        assert_eq!(last_two_band_steps(0x21), Some(3));
        assert_eq!(last_two_band_steps(0x2), None);
        assert_eq!(last_two_band_steps(0), None);
    }
}

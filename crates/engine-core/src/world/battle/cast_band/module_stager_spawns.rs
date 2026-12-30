//! The op-`0x20` calls a module's own parts make into its stager, for the
//! modules whose stager arms only seat more records: PROT 0905 (Vera), 0906
//! (Gizam), 0907 (Nighto), 0908 (Zenoir), 0910 (Swordie), 0911 (Orb), 0912
//! (Freed), 0913 (Nova), the summon-creature modules 0914, 0915, 0917, 0921,
//! 0928..0933, and the capture cells PROT 0938, 0944, 0946, 0950, 0958..0963 and 0965
//! (PROT 0940's stager is a bare `jr ra`). PROT 0909's stager also steps the
//! module's phase and runs through [`World::run_viguro_stager_calls`].

use super::*;
use legaia_engine_cast::cast_module_ticks::{
    ALURU_STAGER_FADE_IN, ALURU_STAGER_FADE_OUT, CALL_WAVE_WAVE_RECORD, FREED_STAGER_FADE,
    MULE_STAGER_FADE_ARM, MULE_STAGER_FADES, aluru_stager_spawns, blade_breath_cell_stager_spawns,
    call_wave_stager_spawns, chaos_breath_cell_stager_spawns, dead_end_crisis_stager_spawns,
    death_game_stager_spawns, doomsday_stager_spawns, enemy_cast_stager_spawns,
    freed_stager_spawns, gizam_stager_spawns, guilty_cross_cell_stager_spawns, horn_stager_spawns,
    nighto_stager_spawns, nova_stager_spawns, orb_stager_spawns, spoon_stager_spawns,
    swordie_stager_spawns, theeder_stager_spawns, vera_stager_spawns, zenoir_stager_spawns,
};
use legaia_engine_cast::cast_module_ticks::{
    GENOCIDAL_CANNON_STAGER_FADE, GenocidalCannonMuzzle, MEGATON_PRESS_HELD_WHITE,
    MEGATON_PRESS_WHITE_OUT, blazing_slash_stager_spawns, genocidal_cannon_stager_spawns,
    megaton_press_stager_spawns, plasma_strike_stager_spawns, rolling_flare_stager_spawns,
};
use legaia_engine_cast::cast_module_ticks::{
    PALMA_SKY_HANDLE, PALMA_STAR_DISC_RECORD, barra_stager_spawns, gola_gola_stager_spawns,
    iota_stager_spawns, jedo_stager_spawns, meta_stager_spawns, mule_stager_spawns,
    mushura_stager_spawns, palma_stager_spawns, terra_stager_spawns,
};
use legaia_engine_cast::cast_module_ticks::{
    kemaro_stager_spawns, ozma_stager_spawns, ultimate_rave_stager_spawns,
};

/// The slot PROT 0959 parks its held white in (`sw v0,0x102C(ctx)` at
/// `0x801F85FC`).
const MEGATON_PRESS_FADE_SLOT: legaia_overlay_images::cast_presentation::HandleSlot =
    legaia_overlay_images::cast_presentation::HandleSlot::Ctx(0x102C);

impl World {
    /// Whether module `entry`'s stager arms are run off its parts' op-`0x20`
    /// calls by [`Self::run_part_stager_calls`].
    pub(in crate::world) fn runs_part_stager_calls(entry: u32) -> bool {
        matches!(
            entry,
            935 | 936
                | 937
                | 941
                | 957
                | 943
                | 945
                | 956
                | 942
                | 951
                | 953
                | 955
                | 964
                | 948
                | 904
                | 905
                | 906
                | 907
                | 908
                | 910
                | 911
                | 912
                | 913
                | 914
                | 915
                | 916
                | 917
                | 919
                | 918
                | 921
                | 924
                | 925
                | 928
                | 929
                | 930
                | 931
                | 932
                | 933
                | 934
                | 938
                | 940
                | 944
                | 946
                | 950
                | 958
                | 959
                | 960
                | 961
                | 962
                | 963
                | 965
        )
    }

    /// The body point `+0x3C..+0x40` a stager call reads off the summon
    /// creature, `None` with no creature seated. PROT 0908's arm 1 and PROT
    /// 0906's arms 4 / 5 take it (PROT 0908: `a0 = creature + 0x3C` at
    /// `0x801F83E0..0x801F83EC`, the flash on an unaligned copy of the same
    /// eight bytes): the display trio, the pose centroid off the ground pair
    /// at its height `+0x3E`.
    ///
    /// The trio is the one the pass before drew with. Only the draw's pose
    /// decode stores `+0x3C..+0x40` (`FUN_8004998C`, from `FUN_80048A08`),
    /// and a stager call runs in a part's tick, ahead of this pass's draw: a
    /// RAM image inside PROT 0908's arm 7 holds each ray group on the
    /// centroid of the clip cursor one pass back (`(278, -334, -2540)` and
    /// `(278, -338, -2546)` for the groups seated on cursors `560` and
    /// `640`). Off the battle cadence, where no pass snapshot is taken, it is
    /// the live pose's.
    pub(in crate::world) fn stager_creature_body(&self) -> Option<[i16; 3]> {
        self.casting
            .summon_actor_slot
            .map(usize::from)
            .filter(|&s| self.actors.get(s).is_some_and(|a| a.active))
            .and_then(|s| {
                let (x, z) = self
                    .battle
                    .readout_pairs
                    .get(s)
                    .copied()
                    .flatten()
                    .or_else(|| self.live_body_pair(s))?;
                let y = self.battle_readout_trio(s)?[1] as i16;
                Some([x, y, z])
            })
    }

    /// Run the op-`0x20` calls module `entry`'s parts made since its last
    /// tick through the module's stager, in call order, seating what each
    /// arm seats ([`gizam_stager_spawns`], [`nighto_stager_spawns`],
    /// [`zenoir_stager_spawns`], [`freed_stager_spawns`]). PROT 0906's
    /// arms 0..2 (the flash pair, the creature shown, the phase release)
    /// stay on its director's phase-5 clock; PROT 0912's arm 6 is a fade,
    /// PROT 0929's arm 3 two.
    ///
    /// Retail runs the call inside the part's own move-VM step, so its
    /// records are seated on that frame. The engine queues the call
    /// (`MoveVmHostImpl::ext_20`) and runs it right after the frame's part
    /// tick (`World::tick_summon`), seating the records on the caller's frame
    /// with the seater's own VM run and no part tick until the next frame;
    /// the module's tick runs whatever a part ticked elsewhere left queued.
    ///
    /// A pool spawn an arm makes (PROT 0919's and 0941's arm 1) is made
    /// ahead of the frame's effect-pool walker in retail: the part's move-VM
    /// step runs in the tick pass and the walker in the draw tick behind it
    /// (`jal 0x801E0080` at `0x80048128`). Called from the part tick, which
    /// the engine runs after the walker, the master takes the `walked`
    /// sweeps the walker already gave the rest (`Pool::catch_up_master`);
    /// called from the module tick, which runs ahead of it, `walked` is `0`.
    ///
    /// REF: FUN_801F7740 (PROT 0906's stager), FUN_801F7FA8 (PROT 0907's),
    /// FUN_801F8310 (PROT 0908's), FUN_801F835C (PROT 0912's), each reached
    /// through `gp[+0x714]`
    pub(in crate::world) fn run_part_stager_calls(&mut self, entry: u32, walked: u8) {
        // The seats of the arms run inside their caller's step (PROT
        // 0925's), in call order.
        for (s, reached) in std::mem::take(&mut self.casting.module_stager_seats) {
            let before = self
                .casting
                .active_summon
                .as_ref()
                .map_or(0, |sc| sc.parts.len());
            self.casting.seat_stager_spawn(entry, &s);
            // Every ring but the first is seated with an earlier one behind
            // the emitter, so retail's walk reaches it on that frame: a
            // recording first shows each one `0x80 * step` along.
            if reached && let Some(sc) = self.casting.active_summon.as_mut() {
                for p in sc.parts.iter_mut().skip(before) {
                    p.walk_reached = true;
                }
            }
        }
        let calls = std::mem::take(&mut self.casting.module_stager_calls);
        // A capture cell's stager runs only for the body whose arms seat
        // per arm; its other bodies keep the pager's whole-set placement,
        // which already holds the records the stager would seat. Once the
        // band has left `0x70` the body is the one it last ran: a part still
        // live calls the stager through `gp[+0x714]` as before, and PROT
        // 0953's charge emitter `0x801F78CC` seats its rays on through the
        // "saving up his strength" line (state `0x51`) on a retail recording.
        let per_arm = match self.casting.capture_spell {
            Some(s) => self.capture_per_arm_entry(s),
            None => self.casting.module_per_arm_entry,
        };
        if matches!(
            entry,
            938 | 940 | 941 | 942 | 944 | 945 | 950 | 951 | 953 | 955 | 958 | 959 | 960 | 962 | 963
        ) && per_arm != Some(entry)
        {
            return;
        }
        // A host without the creature's seat falls back to the director's
        // seat.
        let display = self.stager_creature_body();
        let body = display
            .or_else(|| {
                self.casting
                    .module_cam
                    .creature
                    .map(|c| (c, self.casting.module_cam.creature_live))
                    .map(|(c, live)| match live {
                        Some(l) => [l.x, c.y, l.z],
                        None => [c.x, c.y, c.z],
                    })
            })
            .or_else(|| {
                self.casting
                    .module_cam
                    .creature_live
                    .map(|l| [l.x, l.y, l.z])
            })
            .unwrap_or([0; 3]);
        // Whether a call earlier in this batch seated anything. The allocator
        // appends at the list's tail (`FUN_80020454`) and the walk reads a
        // node's `next` before its tick (`lw s1,0x0(s1)` at `0x800251D8`), so
        // once an earlier caller has seated, every later caller has a node
        // behind it when the walk reaches it, the last original node
        // included, and what that caller seats is reached on the same walk.
        // Death Game's four face cards each seat their back (PROT 0957's
        // stager arm 0): a `--retail-parts` recording turns all four backs a
        // full step on the seating pass, the fourth too. Held to PROT 0957,
        // the module it is measured on: taken for every module, it lost
        // films whose batches are not one walk's calls in walk order
        // (`cort_evolved_card_pre_doomsday__B4` .9950 -> .9860, `s8E`
        // .9824 -> .9775).
        const DEATH_GAME_ENTRY: u32 = 957;
        let mut seated_in_batch = false;
        // What this batch's seat-run calls linked, as (caller's place when it
        // called, place taken, count), in call order.
        let mut linked: Vec<(usize, usize, usize)> = Vec::new();
        for (arm, caller) in calls {
            let caller = legaia_engine_cast::cast_module_ticks::StagerCaller {
                walk_successor: caller.walk_successor
                    || (seated_in_batch && entry == DEATH_GAME_ENTRY),
                ..caller
            };
            self.casting.stager_arm_calls_run = self.casting.stager_arm_calls_run.wrapping_add(1);
            // PROT 0906's arms 0..=2 touch the module's state, not the pool:
            // arm 0's flash pair opens on the module's next tick
            // (`World::run_gizam_record_calls`), and arm 1 shows the creature
            // in this pass's picture (`World::show_gizam_creature`).
            // Arm 2's release is the caller's frame: the pass ends on phase 6
            // (`0x801F7848`), and the next one runs arm 6 under its own key.
            // The call runs in the frame tail, after the pass took its step
            // under arm 5's key, so the pass is priced again on the phase it
            // now leaves on, as PROT 0909's rendezvous is: the `0x84`
            // recording's frame behind the call opens on phase 6 at step `3`
            // where arm 5's frames ran `4`, and its yaw counter drifts `4`
            // (`4 * step / 3`) where a step-`4` pass drifts `5`.
            if entry == 906 && arm <= 2 {
                if arm == 2
                    && self.casting.module_phase
                        == legaia_engine_cast::seru_magic_ticks::GIZAM_MISSING_ARM
                    && self.gizam_record_runs()
                {
                    self.casting.module_phase += 1;
                    self.reprice_pass_on_rendezvous();
                } else if arm == 1 && self.gizam_record_runs() {
                    self.show_gizam_creature();
                } else {
                    self.casting.module_gizam_calls.push(arm);
                }
                continue;
            }
            let stager_fades: &[_] = match (entry, arm) {
                (912, 6) => std::slice::from_ref(&FREED_STAGER_FADE),
                (916, 1) => std::slice::from_ref(&ALURU_STAGER_FADE_IN),
                (916, 2) => std::slice::from_ref(&ALURU_STAGER_FADE_OUT),
                (929, MULE_STAGER_FADE_ARM) => &MULE_STAGER_FADES,
                (963, 2) => std::slice::from_ref(&GENOCIDAL_CANNON_STAGER_FADE),
                (948, 0) => std::slice::from_ref(
                    &legaia_engine_cast::cast_module_ticks::CROSS_BEAM_STAGER_FADE,
                ),
                _ => &[],
            };
            let fade_id = if entry == 948 {
                legaia_engine_cast::cast_module_ticks::CROSS_BEAM_STAGER_FADE_ID
            } else {
                1
            };
            if !stager_fades.is_empty() {
                for t in stager_fades {
                    let mut fade = None;
                    legaia_engine_system::fade::spawn_fade(
                        &mut fade,
                        &legaia_engine_battle_vm::battle_action::summon_fade_template(t),
                        fade_id,
                    );
                    // A call out of the caller's seat run comes ahead of the
                    // frame's walks, which step the new fade once: Aluru's
                    // `0x801F8B88` calls arm 1 ahead of its first wait, and
                    // the white stands a step up its ramp on arm 3's way out.
                    if caller.seat_run {
                        let step = self.battle_frame_step().max(1);
                        fade.iter_mut().for_each(|f| {
                            f.step_vsyncs(step);
                        });
                        self.presentation.module_fades.extend(fade);
                    } else {
                        self.presentation.module_fades_next_pass.extend(fade);
                    }
                }
                continue;
            }
            // PROT 0905's arm 0 first lifts its caller, arm 5's first glow,
            // to the sparks' height (`sh v0,0x16(s3)` at `0x801F80B0`).
            if entry == 905
                && arm == 0
                && let Some(glow) = self.casting.active_summon.as_mut().and_then(|s| {
                    s.parts.iter_mut().find(|p| {
                        p.tag == Some(legaia_engine_cast::cast_module_ticks::VERA_SPARK_CALLER)
                    })
                })
            {
                glow.state.world_y = legaia_engine_cast::cast_module_ticks::VERA_SPARK_HEIGHT;
            }
            // PROT 0946's arm 1 fills a sixteen-slot handle table, and the
            // module's epilogue frees every slot whose part has ended, on
            // every pass (`+0x10 & 8` -> `sw zero`, `0x801F7654..0x801F7690`):
            // the waves still live.
            let waves = self.casting.active_summon.as_ref().map_or(0, |sc| {
                sc.parts
                    .iter()
                    .filter(|p| p.tag == Some(CALL_WAVE_WAVE_RECORD) && !p.finished)
                    .count()
            });
            // PROT 0963's arms 1 and 3 aim off battle slot 3
            // (`lw v0,0xC(v1)` off `0x801C9370`).
            let muzzle = self
                .actors
                .get(3)
                .map(|a| GenocidalCannonMuzzle {
                    pos: [
                        a.move_state.world_x,
                        a.move_state.world_y,
                        a.move_state.world_z,
                    ],
                    facing: a.battle.facing_angle as i16,
                })
                .unwrap_or_default();
            let phase = self.casting.module_phase;
            let mut barra_counter = self.casting.module_barra_counter;
            let mut ozma_word = self.casting.module_ozma_word;
            let mut rand = || self.next_rand();
            let spawns = match entry {
                906 => gizam_stager_spawns(arm, caller, body, &mut rand),
                907 => nighto_stager_spawns(arm, caller, &mut rand),
                908 => zenoir_stager_spawns(arm, caller, body, &mut rand),
                905 => vera_stager_spawns(arm, caller, &mut rand),
                910 => swordie_stager_spawns(arm, caller),
                904 => theeder_stager_spawns(arm, caller),
                911 => orb_stager_spawns(arm, caller),
                913 => nova_stager_spawns(arm, caller),
                912 => freed_stager_spawns(arm, caller, &mut rand),
                930 => horn_stager_spawns(arm, caller, &mut rand),
                914 => gola_gola_stager_spawns(arm, caller),
                915 => mushura_stager_spawns(arm, caller),
                916 => aluru_stager_spawns(arm, caller, &mut rand),
                919 => spoon_stager_spawns(arm, caller),
                917 => barra_stager_spawns(arm, caller, &mut barra_counter),
                921 => iota_stager_spawns(arm, caller, &mut rand),
                928 => palma_stager_spawns(arm, caller, &mut rand),
                929 => mule_stager_spawns(arm, caller, &mut rand),
                931 => jedo_stager_spawns(arm, caller),
                932 => meta_stager_spawns(arm, caller),
                933 => terra_stager_spawns(arm, caller),
                918 => kemaro_stager_spawns(arm, caller),
                924 => ultimate_rave_stager_spawns(arm, caller),
                934 => ozma_stager_spawns(arm, caller, &mut ozma_word, &mut rand),
                938 => chaos_breath_cell_stager_spawns(arm, caller),
                // PROT 0940's stager `FUN_801F82CC` is a bare `jr ra`.
                940 => Vec::new(),
                944 => guilty_cross_cell_stager_spawns(arm, caller),
                959 => megaton_press_stager_spawns(arm, caller, &mut rand),
                958 => blazing_slash_stager_spawns(arm, caller),
                950 => rolling_flare_stager_spawns(arm, caller),
                963 => genocidal_cannon_stager_spawns(arm, caller, muzzle),
                960 => plasma_strike_stager_spawns(arm, caller),
                946 => call_wave_stager_spawns(arm, caller, phase, waves, &mut rand),
                961 => dead_end_crisis_stager_spawns(arm, caller, &mut rand),
                962 => blade_breath_cell_stager_spawns(arm, caller),
                965 => doomsday_stager_spawns(arm, caller),
                957 => death_game_stager_spawns(
                    arm,
                    caller,
                    self.casting.module_cam.death_game.table,
                    self.casting.module_cam.death_game.cards,
                ),
                935 | 936 | 937 | 941 | 942 | 943 | 945 | 951 | 953 | 955 | 956 | 964 => {
                    let roll = self.battle.monster_ai_state.counter() as u8;
                    enemy_cast_stager_spawns(entry, arm, caller, roll, &mut || self.next_rand())
                }
                _ => Vec::new(),
            };
            self.casting.module_barra_counter = barra_counter;
            self.casting.module_ozma_word = ozma_word;
            // PROT 0919's arm 1 and PROT 0941's arm 1 also spawn into the
            // `efect.dat` pool (`FUN_801DFDF0`).
            if let Some(fx) =
                legaia_engine_cast::cast_module_ticks::stager_effect(entry, arm, caller)
            {
                self.spawn_effect_caught_up(fx.id, fx.pos, fx.angle as u16, walked);
            }
            // PROT 0959's arm 2 flushes the pool, kills the held white its
            // arm 3 parked at `ctx[+0x102C]` and fades white out before its
            // seats (`0x801F8478..0x801F84D4`).
            if entry == 959 && arm == 2 {
                self.casting.flush_module_part_pool();
                self.casting
                    .module_pres
                    .fades
                    .retain(|f| f.slot != Some(MEGATON_PRESS_FADE_SLOT));
                self.casting
                    .push_megaton_press_fade(&MEGATON_PRESS_WHITE_OUT, 0x801F_84D4, None);
            }
            let batch_first = self
                .casting
                .active_summon
                .as_ref()
                .map_or(0, |sc| sc.parts.len());
            for s in &spawns {
                let before = self
                    .casting
                    .active_summon
                    .as_ref()
                    .map_or(0, |sc| sc.parts.len());
                self.casting.seat_stager_spawn(entry, s);
                // PROT 0928's arm 4 parks the star disc's handle where arm
                // `0x11`'s exit kills it: its program loops, so an unparked
                // disc stayed on screen to the end of the battle.
                if entry == 928 && s.record == PALMA_STAR_DISC_RECORD {
                    self.casting.park_module_part(
                        legaia_overlay_images::cast_presentation::HandleSlot::Abs(PALMA_SKY_HANDLE),
                        s.record,
                    );
                }
                // Retail's walk reaches what a caller with a node behind it
                // seats (`SummonScene::seat_walk`).
                if caller.walk_successor
                    && let Some(sc) = self.casting.active_summon.as_mut()
                {
                    for p in sc.parts.iter_mut().skip(before) {
                        p.walk_reached = true;
                    }
                }
            }
            // A seat run's call seats before the arm places its next record,
            // so those parts link behind the caller and ahead of the rest of
            // the arm's (`SummonScene::link_seats_at`): Zenoir's floor ring
            // `0x801F869C`, called for by the flash `0x801F8584`, stands
            // ahead of the two ground sheets arm 4 places after it, which
            // paint under it where they share an entry.
            if caller.seat_run
                && let Some(sc) = self.casting.active_summon.as_mut()
                && sc.parts.len() > batch_first
            {
                let n = sc.parts.len() - batch_first;
                let mut at = caller.place;
                for &(_, place, count) in &linked {
                    if place <= at {
                        at += count;
                    }
                }
                let own = linked.iter().filter(|l| l.0 == caller.place);
                at += 1 + own.map(|l| l.2).sum::<usize>();
                sc.link_seats_at(batch_first, at);
                linked.push((caller.place, at, n));
            }
            seated_in_batch |= !spawns.is_empty();
            if entry == 959 && arm == 3 {
                self.casting.push_megaton_press_fade(
                    &MEGATON_PRESS_HELD_WHITE,
                    0x801F_85E8,
                    Some(MEGATON_PRESS_FADE_SLOT),
                );
            }
        }
    }

    /// Spawn one of PROT 0959's stager fades into the presentation hook's
    /// fade list, parked at `slot` (which the module's arm `0x0F` and the
    /// stager's arm 2 kill).
    pub(in crate::world::battle::cast_band) fn push_stager_fade(
        &mut self,
        t: &legaia_engine_battle_vm::battle_action::SummonFadeTemplate,
        site: u32,
        slot: Option<legaia_overlay_images::cast_presentation::HandleSlot>,
    ) {
        self.casting.push_megaton_press_fade(t, site, slot);
    }
}

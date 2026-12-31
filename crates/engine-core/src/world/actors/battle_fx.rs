//! Battle actor effects: the per-actor effect-script step, the animation cue
//! walk and its SFX routing, ghost / burn / weapon-trail draws, impact tint and
//! impact FX, the stage ambient, the defeat sink and the tween target.

use super::*;
use legaia_engine_mode::mode::SceneMode;

/// The entry counter `gp+0x330` from which the frame driver loads the
/// fight's stage (`sltiu v0,a0,0x84` at `0x80046F04`, then
/// `jal 0x800513F0` at `0x80046F74` while `ctx[+0x11]` is clear).
pub(crate) const ENTRY_STAGE_LOAD_COUNTER: u32 = 0x84;
/// The modules whose arms store `+0x21C = 2` and `+0x225 = 2` together on
/// their creature: Gimard `0x801F75E4`, Vera `0x801F7BD8`, Nighto `0x801F7E5C`,
/// Zenoir `0x801F7D94`, Viguro `0x801F78F8`, Mushura `0x801F7D98`, Barra
/// `0x801F7FE4`, Palma `0x801F7CA8`, Ozma `0x801F9184`. Kemaro's `2`
/// (`0x801F89B0`) stands alone and keeps arm 2's clip gate.
const CREATURE_FADE_MODULES: [u32; 9] = [903, 905, 907, 908, 909, 915, 917, 928, 934];

/// The stage loader's entry fade-in length (`li v0,0x14` at `0x80051CFC`).
pub(crate) const BATTLE_ENTRY_FADE_FRAMES: i16 = 0x14;
/// The id both entry fades are spawned with (`li a1,0x1`), their OT layer.
pub(crate) const BATTLE_ENTRY_FADE_ID: i16 = 1;
/// The formation head the stage loader hides at load (`li v0,0xb5` at
/// `0x80051998`): the evolved Cort, whom PROT 0968 drops in.
const ARRIVAL_HIDDEN_MONSTER: u16 = 0xB5;

/// Frame 0 of the `queued` clip as the decoder's last-key blend walks it for a
/// playing stream of `playing_parts` channels.
///
/// The loop bound is the playing stream's own part count (`lbu v1,0x0(s4)` at
/// `0x80049BE8` and `0x8004A25C`), and both pointers step nine bytes a part
/// (`addiu a0,a0,0x9` / `addiu t4,t4,0x9`), so a queued stream with fewer parts
/// is read on into its second frame. Noa's surplus-channel swings do that: a
/// 17-part claw swing that ends into her 15-part idle leans channels 15 and 16
/// toward the idle's second keyframe, parts 0 and 1, and the body pair, the
/// centroid of all seventeen, moves with them.
// PORT: FUN_8004998C (the part walk `0x80049C18..0x8004A278`)
fn queued_first_frame(
    queued: &legaia_actor_formats::monster_archive::MonsterAnimation,
    playing_parts: usize,
) -> Option<Vec<legaia_actor_formats::monster_archive::PartPose>> {
    let mut frame = queued.frames.first()?.clone();
    let own = usize::from(queued.variant_track.stream_parts);
    if own != 0 {
        for (part, pose) in frame.iter_mut().enumerate().take(playing_parts).skip(own) {
            if let Some(next) = queued.frames.get(part / own) {
                *pose = next[part % own];
            }
        }
    }
    Some(frame)
}

impl World {
    /// Walk actor `i`'s committed effect script for one frame and queue the
    /// resulting spawn requests (drained via
    /// [`World::drain_battle_effect_spawns`]). The engine seat of the retail
    /// per-frame call `FUN_80047430` -> `FUN_801DEA50`: the block is the
    /// committed clip's disc entry head, the cursor persists at
    /// [`Actor::battle_effect_cursor`], the facing comes from the SM's
    /// bearing writes (`BattleActor::facing_angle`), and the move-power map
    /// is the installed [`legaia_engine_battle::move_power::MovePowerCatalog`]'s id-index
    /// map when present.
    ///
    /// The terminator's context writes land in [`legaia_engine_battle_loop::cast_fx_state::CastFxState::move_fx_streak`] -
    /// the `ctx[+0x1014]` / `+0x6C6` / `+0x1144` block the afterimage streak
    /// projects from ([`legaia_engine_effects::action_effect_script::MoveFxStreak`]).
    // REF: FUN_80047430 (the retail caller this substitutes for)
    pub(in crate::world) fn step_actor_effect_script(&mut self, i: usize, frame: i16) {
        self.step_actor_effect_script_from(i, frame, None, None);
    }

    /// [`Self::step_actor_effect_script`] with the actor standing on `stand`
    /// in place of its live position: the post-commit walk reads the
    /// position ahead of the pass's back-off and root motion (the walks at
    /// `0x80047BF0..0x80047C34` precede `0x80047C3C..0x80047E18`), which the
    /// engine's pass has already stepped by the time it re-walks a commit -
    /// and with heading `yaw`, the one the seat's own slice left
    /// ([`Self::battle_node_yaw`]): a later seat's hit walk may have turned
    /// the body since. Speed Wolf's clip strikes twice a pass apart
    /// (`battle_map03_speed_wolf_strike`): the pass the second hit turns Noa
    /// is the one her first reaction commits on, and retail throws that
    /// reaction's rays along the first hit's heading.
    // REF: FUN_80047430 (the post-commit walk ahead of the root motion)
    pub(in crate::world) fn step_actor_effect_script_from(
        &mut self,
        i: usize,
        frame: i16,
        stand: Option<[i16; 3]>,
        yaw: Option<u16>,
    ) {
        use legaia_engine_effects::action_effect_script as fx;
        self.reseat_effect_follow_handle(i, stand);
        let Some(actor) = self.actors.get(i) else {
            return;
        };
        let Some(script) = actor.battle_effect_script.as_ref() else {
            return;
        };
        if actor.battle_effect_cursor >= fx::MAX_CURSOR {
            return;
        }
        let frame = u8::try_from(frame.max(0)).unwrap_or(u8::MAX);
        let stand = stand.unwrap_or([
            actor.move_state.world_x,
            actor.move_state.world_y,
            actor.move_state.world_z,
        ]);
        let script_actor = fx::EffectScriptActor {
            cursor: actor.battle_effect_cursor,
            facing: yaw.unwrap_or(actor.battle.facing_angle),
            world: (
                i32::from(stand[0]),
                i32::from(stand[1]),
                i32::from(stand[2]),
            ),
            // Retail scales offsets by the render node's scale
            // (`actor[+0x22C][+0x72]`, `BattleActor::render_scale`): unity on
            // every body but one a cast module resizes (PROT 0929's and
            // 0927's half-scale monster row).
            scale: actor.battle.render_scale.unwrap_or(1 << 12),
            scope: actor.battle.active_target,
            action: actor.battle.params.first().copied().unwrap_or(0),
            suppressed: actor
                .battle
                .flag_bits
                .has(legaia_engine_battle_vm::battle_action::ActorFlags::FX_SUPPRESSED),
            // `FUN_801DF570`'s inputs: this actor's live pair and its
            // target's seat pair. A scope byte naming no seated actor (the
            // `8` / `9` whole-side codes) leaves the clamp without a
            // separation to measure.
            approach: self
                .actors
                .get(usize::from(actor.battle.active_target))
                .map(|_| {
                    let (ref_x, ref_z) =
                        self.battle_seat_of(usize::from(actor.battle.active_target));
                    legaia_engine_battle_vm::battle_approach::ApproachPose {
                        x: stand[0],
                        z: stand[2],
                        ref_x,
                        ref_z,
                    }
                }),
        };
        // The catalog's map is based at 0x801F4E63 (`map[move_id]`); the
        // stepper's terminator reads the 0x801F4E64-based view (`map[action
        // - 1]`), so skip the first byte - same bytes, reconciled bases.
        let map = self
            .tables
            .move_power
            .as_ref()
            .and_then(|cat| cat.id_index_map_bytes().get(1..))
            .unwrap_or(&[]);
        let step = fx::step_effect_script(
            legaia_engine_system::rotation_lut::retail_rotation_lut(),
            script,
            script_actor,
            frame,
            map,
        );
        let cursor = step.cursor;
        // The table arm's code substitution (`0x801DF054..0x801DF094`): code
        // `0` reads as `9` while the context's **active** actor (`ctx[+0x13]`,
        // not the stepped one) has the dynamic art slot `0x11` committed in
        // `+0x1D9`. Every later read of the code - the `0x801F6418` CLUT map,
        // the `4` / `6` scale arms, the prototype table `0x801F6324` - takes
        // the substituted one, so an art's ray burst (code `9`, the purple
        // pool `9` mesh) replaces the plain swing's (code `0`, the red pool
        // `8` twin) - `battle_melee_hit_spark`'s Somersault.
        // (`fx::table_effect_code`).
        let active_anim = self
            .actors
            .get(usize::from(self.battle_ctx.active_actor))
            .map_or(0, |a| a.battle.current_anim);
        let mut floor_parts = 0usize;
        for s in &step.spawns {
            if s.direct && fx::seats_floor_part(s.effect) {
                floor_parts += 1;
            }
            let mut effect = s.effect & !fx::EFFECT_DIRECT_BIT;
            if !s.direct {
                effect = fx::table_effect_code(effect, active_anim);
            }
            self.battle.effect_spawns.push(
                legaia_engine_battle::battle_events::BattleEffectSpawn {
                    actor_slot: i as u8,
                    effect,
                    direct: s.direct,
                    at: s.at,
                    facing: script_actor.facing,
                    homing_slot: None,
                    table_scale: s.table_scale,
                    follow_legs: (!s.direct && fx::FOLLOW_HANDLE_CODES.contains(&effect))
                        .then_some(s.legs),
                },
            );
        }
        // The direct arm's codes `0x81..=0x83` seat the floor part after the
        // pool spawn (`0x801DEEC0..0x801DEF08`): prototype
        // [`fx::FLOOR_PART_RECORD`] on the actor's body pair at height `0`,
        // scaled by twice its render node's `+0x58`.
        for _ in 0..floor_parts {
            self.seat_effect_floor_part(i);
        }
        // Terminator sink: install the staged move-power record's `+0x04`
        // word and the launch position into the move-FX streak block. The
        // record id the terminator resolves indexes the same table
        // `MovePowerCatalog` holds, so the `+0x6C6` word is that record's
        // `counter_init()`.
        if let Some(band) = step.homing_band {
            // `ctx[+0x1014]` is the table base plus `index * 26`: the
            // record by table index, not by move id.
            let record = step
                .move_power_offset
                .map(|off| off / fx::MOVE_POWER_STRIDE);
            let counter = record
                .and_then(|idx| self.tables.move_power.as_ref()?.record_at_index(idx))
                .map(|rec| rec.counter_init());
            self.casting.move_fx_streak.install(&step, counter);
            if let Some(launch) = step.launch {
                self.seed_homing_slots(i, band, record, launch);
                if step.launch_run {
                    self.spawn_launch_run(i, record);
                }
            }
        }
        if let Some(actor) = self.actors.get_mut(i) {
            actor.battle_effect_cursor = cursor;
        }
    }

    /// The stepper's prologue (`0x801DEA50..0x801DEBEC`): drop the
    /// `ctx[+0x1028]` follow handle once its part has retired (`+0x10` bit
    /// `3`, `0x801DEA88..0x801DEAAC`), then, when the stepped actor `i` is
    /// the context's active actor (`ctx[+0x13]`, `0x801DEABC`), re-seat the
    /// handle at that actor: its position, `y` less the stashed leg, `x` / `z`
    /// offset by the stashed legs rotated at its current facing `+ 0x800`
    /// ([`legaia_engine_effects::action_effect_script::follow_reseat`]). A
    /// cast clip's ray burst (code `0xA`) so rides along with a caster that
    /// steps through its clip, as Songi's Hyper Wave does.
    ///
    /// PORT: FUN_801DEA50 (`0x801DEA88..0x801DEBE4`, the follow-handle prologue)
    ///
    /// `stand` is where the actor stood when retail's walk ran, for the
    /// post-commit walk ([`Self::step_actor_effect_script_from`]): the
    /// prologue re-seats the handle ahead of the pass's back-off and root
    /// motion, so on the pass a clip commits the part stays where the body
    /// was and follows its first step a pass later. A `--retail-parts`
    /// recording of Maximum Blow holds the burst at `(-231, 556)` on the
    /// pass its clip commits and at `(-228, 549)` on the next.
    fn reseat_effect_follow_handle(&mut self, i: usize, stand: Option<[i16; 3]>) {
        use legaia_engine_effects::action_effect_script as fx;
        for scene in &mut self.casting.active_action_fx {
            if scene.follow_legs.is_some() && scene.parts.first().is_none_or(|p| p.finished) {
                scene.follow_legs = None;
            }
        }
        if i != usize::from(self.battle_ctx.active_actor) {
            return;
        }
        let held = stand.and_then(|_| self.battle_node_yaw(i));
        let Some(actor) = self.actors.get(i) else {
            return;
        };
        let stand = stand.unwrap_or([
            actor.move_state.world_x,
            actor.move_state.world_y,
            actor.move_state.world_z,
        ]);
        let world = (
            i32::from(stand[0]),
            i32::from(stand[1]),
            i32::from(stand[2]),
        );
        let facing = held.unwrap_or(actor.battle.facing_angle);
        let lut = legaia_engine_system::rotation_lut::retail_rotation_lut();
        for scene in &mut self.casting.active_action_fx {
            if let Some(legs) = scene.follow_legs {
                scene.drag_handle(fx::follow_reseat(lut, world, facing, legs));
            }
        }
    }

    /// Walk actor `i`'s committed clip's **animation cue track** for one
    /// frame - the engine seat of retail's `FUN_80047430` -> `FUN_800508DC`
    /// call (`0x800478E4` / `0x80047C34`, the same `(slot, entry, frame)`
    /// arguments the effect-script stepper takes). The track is the entry's
    /// `+0x54` `(frame, cue)` run, read off the committed entry head
    /// ([`Actor::battle_effect_script`]); the cursor is
    /// [`Actor::battle_anim_cue_cursor`].
    ///
    /// Every fired cue goes through the battle sound funnel `FUN_8004FE5C`
    /// ([`legaia_engine_battle::sfx_cue::route_sfx_cue`]) with the actor's **retail**
    /// actor-table index as the category: the `>= 0x100` party arm starts a
    /// CD-XA clip ([`AudioState::battle_xa_cues`]), everything else lands in
    /// the SFX ring both hosts drain ([`World::take_sfx_ring_ops`]) - a
    /// runtime-bank id (`>= 0x200`) after its `bse.dat` row's `+4` category
    /// has been written. That category is the actor's render-node `+0x80`
    /// byte ([`Self::battle_sound_category`]), the literal `2` for a party
    /// cue `>= 0xA7`.
    ///
    /// This is what an ordinary swing, a footstep, a knockdown and a
    /// monster's attack sound like: none of those sounds is emitted by the
    /// battle-action SM or the melee kernel.
    // REF: FUN_80047430 (the retail caller this substitutes for)
    pub(in crate::world) fn step_actor_anim_cues(&mut self, i: usize, frame: i16) {
        use legaia_engine_battle::anim_cue::{
            AnimCueActor, AnimCueEmit, AnimCueSlot, walk_anim_cues,
        };
        let Some(actor) = self.actors.get(i) else {
            return;
        };
        let Some(head) = actor.battle_effect_script.as_ref() else {
            return;
        };
        let track: Vec<AnimCueSlot> =
            (0..usize::from(legaia_engine_battle::anim_cue::ANIM_CUE_TRACK_LEN))
                .map_while(|k| {
                    let o = legaia_engine_battle::anim_cue::ANIM_CUE_TRACK_OFFSET + k * 4;
                    let b = head.get(o..o + 4)?;
                    Some(AnimCueSlot {
                        frame: u16::from_le_bytes([b[0], b[1]]),
                        cue: u16::from_le_bytes([b[2], b[3]]),
                    })
                })
                .collect();
        if track.first().is_none_or(|s| s.cue == 0) {
            return;
        }
        let cursor = actor.battle_anim_cue_cursor;
        let anim_id = head.get(0x77).copied().unwrap_or(0);
        let category = self.retail_actor_category(i as u8);
        let party = category < 3;
        let char_id = if party {
            self.party_roster_slot(i) as u8 + 1
        } else {
            0
        };
        // Record `+0xF8 & 0x2000` - bit `32 + 13` of the ability bitfield
        // at `+0xF4`.
        let voice_muted = party
            && self
                .party
                .roster
                .members
                .get(self.party_roster_slot(i))
                .is_some_and(|r| r.ability_bits()[5] & 0x20 != 0);
        let cue_actor = AnimCueActor {
            slot: category,
            char_id,
            anim_id,
            voice_muted,
            cd_busy: self.audio.battle_xa_busy_frames > 0,
        };
        let key = u8::try_from(frame.max(0)).unwrap_or(u8::MAX);
        let walk = walk_anim_cues(&cue_actor, &track, cursor, key, &mut || {
            self.next_rand() as i32
        });
        if walk.cursor_committed
            && let Some(a) = self.actors.get_mut(i)
        {
            a.battle_anim_cue_cursor = walk.cursor;
        }
        // Each cry the walk reached bumps the seat's record `+0x98`, the
        // records page's Knockouts word (`lw` / `addiu 1` / `sw 0x660` off the
        // save block at `0x800509E0..0x800509EC`), ahead of the mute and CD
        // gates.
        let rslot = self.party_roster_slot(i);
        if party
            && walk.shout_tally > 0
            && let Some(rec) = self.party.roster.members.get_mut(rslot)
        {
            let mut r = rec.battle_records();
            r.knockouts = r.knockouts.wrapping_add(walk.shout_tally);
            rec.set_battle_records(r);
        }
        for emit in walk.emits {
            match emit {
                AnimCueEmit::Route { id, slot } => self.route_battle_cue(id, slot),
                AnimCueEmit::Dispatch { id } => self.dispatch_battle_cue(id),
                AnimCueEmit::Suppressed { .. } => {}
            }
        }
    }

    /// One call into the cue dispatcher `FUN_8004FCC8(id)` - the SCUS entry
    /// every battle-overlay and stage-module site uses for a plain "play
    /// this". An id `>= 0x100` is a CD-XA voice: the two gates and the
    /// starter's triple ([`legaia_engine_battle_vm::battle_cast_cue::admit_voice_cue`])
    /// onto [`AudioState::battle_xa_cues`]. Below it the id goes on the SFX
    /// ring as the drainer's descriptor index: `id - 1` under `0x40`
    /// (`addiu a1,s0,-0x1` / `sh a1` at `0x8004FD9C..0x8004FE28`), `id`
    /// itself from there to `0x100` (`sh s0` at `0x8004FDE4`). The de-dup
    /// word `0x8007B724` lives with the drainer on the host, so the ring op
    /// carries the key (`id - 1` under `0x40`, `id + 0x19C` above it) for the
    /// host to compare ([`SfxRingOp::PushUnlessSustained`]).
    // PORT: FUN_8004FCC8 (the whole dispatch; the voice arm's kernel is
    // `admit_voice_cue`, the ring arm's `anim_cue::dispatch_ring_id`)
    pub(in crate::world) fn dispatch_battle_cue(&mut self, id: u16) {
        if id >= 0x100 {
            let raw = self
                .audio
                .xa_cue_durations
                .as_deref()
                .and_then(|t| t.get(usize::from(id - 0x100)).copied());
            let gates = legaia_engine_battle_vm::battle_cast_cue::VoiceCueGates {
                side_band_stage: 0,
                stream_read: self.battle_stream_read_in_flight(),
            };
            if let legaia_engine_battle_vm::battle_cast_cue::VoiceCueVerdict::Play(req) =
                legaia_engine_battle_vm::battle_cast_cue::admit_voice_cue(id, gates, raw)
            {
                self.push_battle_xa_cue(legaia_engine_system::sound_state::XaVoiceClip {
                    clip: req.clip_slot,
                    channel: req.channel,
                    duration_sectors: req.duration_sectors,
                });
            }
            return;
        }
        if let Some(ring) = legaia_engine_battle::anim_cue::dispatch_ring_id(id) {
            let key = if id < 0x40 {
                i32::from(id) - 1
            } else {
                i32::from(id) + 0x19C
            };
            self.audio
                .sfx_ring_ops
                .push(SfxRingOp::PushUnlessSustained {
                    id: ring as i16,
                    key,
                });
        }
    }

    /// One call into the battle sound funnel `FUN_8004FE5C(id, category)`
    /// ([`legaia_engine_battle::sfx_cue::route_sfx_cue`]), with its two outputs placed where
    /// both hosts read them: the CD-XA leg on
    /// [`AudioState::battle_xa_cues`], the ring id on the SFX ring ops - after
    /// the runtime row's `+4` category write the funnel makes first.
    // REF: FUN_8004FE5C
    pub(in crate::world) fn route_battle_cue(&mut self, id: u16, category: u8) {
        let cats: Vec<u8> = (0..8u8).map(|c| self.battle_sound_category(c)).collect();
        let element_of = |c: u8| cats.get(usize::from(c)).copied().unwrap_or(7);
        let durations = self.audio.xa_cue_durations.as_deref();
        let xa_duration_raw = |n: u32| {
            durations
                .and_then(|t| t.get(n as usize).copied())
                .unwrap_or(0)
        };
        let src = legaia_engine_battle::sfx_cue::SfxCueSources {
            element_of: &element_of,
            xa_duration_raw: &xa_duration_raw,
            side_band_streaming: false,
            cd_read_busy: self.battle_stream_read_in_flight(),
        };
        // The last-played word lives with the drainer on the host: the ring op
        // below carries the key, and the router's own compare never matches.
        let mut ring = legaia_engine_battle::sfx_cue::SfxCueRing {
            last_played: u32::MAX,
            ..Default::default()
        };
        let out =
            legaia_engine_battle::sfx_cue::route_sfx_cue(&mut ring, u32::from(id), category, &src);
        log::debug!(
            target: "battle_cue_route",
            "route {id:#x} cat {category} -> ring {:?} xa {:?}",
            out.enqueued,
            out.xa.map(|x| (x.clip, x.channel))
        );
        if let Some(xa) = out.xa
            && xa.duration_sectors > 0
        {
            self.push_battle_xa_cue(xa);
        }
        if let Some(rid) = out.enqueued {
            if let Some(cat) = out.element_write {
                self.write_battle_sfx_category(rid, cat);
            }
            self.audio
                .sfx_ring_ops
                .push(SfxRingOp::PushUnlessSustained {
                    id: rid as i16,
                    key: out.dedupe_key.map_or(-1, |k| k as i32),
                });
        }
    }

    /// The byte the cue funnel writes into a runtime row's `+4` category for
    /// a cue fired by **retail** actor-table index `category` - the actor's
    /// render node `+0x80` byte (`*(0x801C9370[cat] + 0x22C) + 0x80`). It is
    /// a VAB slot, not an element: battle init `FUN_800513F0` seeds every
    /// node with `7` (`0x80051548`), and the battle scene loader
    /// `FUN_800520F0` re-seeds the monsters - `7` for every present monster
    /// (`0x8005225C`, slot 7 then takes `monster.snd` bank `min id - 1`),
    /// then `8` for the monsters carrying the largest id when the formation
    /// mixes ids (`0x8005234C`, slot 8 takes bank `max id - 1`). Slots 7 / 8
    /// are the battle's two `monster.snd` banks (`docs/formats/sfx-table.md`).
    // REF: FUN_800513F0, FUN_800520F0
    /// The `monster.snd` banks this battle opens, as `(VAB slot, bank
    /// index)`: slot `7` takes bank `min id - 1`, and - when the formation
    /// mixes monster ids - slot `8` takes bank `max id - 1`. Empty outside
    /// battle or with no monster seated. Both hosts stage these while the
    /// battle is on screen, which is what makes the monster-side runtime cues
    /// ([`Self::battle_sound_category`]) audible.
    ///
    /// Read off the battle scene loader `FUN_800520F0`: the first pass
    /// (`0x80052218..0x80052288`) keeps the smallest non-zero id of the four
    /// `DAT_8007BD0C` bytes and calls `FUN_8003E104(min - 1, 7, ..)`
    /// (`0x80052288..0x80052294`); the second (`0x800522B8..0x80052308`)
    /// keeps the largest and counts ids that differ from it on the way, and
    /// only a non-zero count reaches `FUN_8003E104(max - 1, 8, ..)`
    /// (`0x80052360..0x8005236C`). `FUN_8003E104` indexes the archive's
    /// sector table with that bank number directly.
    ///
    /// A victory's results sequencer streams the pose's **voice** over slot
    /// 7 (`FUN_8003E104(clip, 7, ..)` at `0x8004ECE4`, installed by
    /// `FUN_8001E54C(7, ..)` at `0x8004ED68`): from the sequence's arming on,
    /// slot 7 answers that bank, which the pose clip's cue `0xA1` (a party
    /// cue below `0xA7`, so category `7`) keys. The list is in load order, so
    /// that bank comes last: a voice longer than the slot runs over slot
    /// `8`'s first bytes, where a monster's own long slot-`7` bank is run
    /// over by slot `8`.
    // REF: FUN_800520F0, FUN_8003E104, FUN_8004E568
    pub fn battle_monster_sound_banks(&self) -> Vec<(u8, u16)> {
        let mut banks = crate::world::monster_sound_banks(
            self.battle_monster_slots()
                .into_iter()
                .map(|(_, id, _)| id)
                .filter(|&id| id != 0),
        );
        if self.mode == legaia_engine_mode::mode::SceneMode::Battle
            && let Some(voice) = self.battle.victory.and_then(|v| v.voice_bank)
        {
            banks.retain(|&(slot, _)| slot != 7);
            banks.push((7, voice));
        }
        banks
    }

    pub(in crate::world) fn battle_sound_category(&self, category: u8) -> u8 {
        if category < 3 {
            return 7;
        }
        // The summon seat's node: no loader store reaches it, and it reads `0` in
        // `gimard_summon_visible` and both `battle_rugi_rogue_rogue_*_mid_cast`
        // states, so a creature's runtime cue keys in the system bank's record.
        if category == 7 {
            return 0;
        }
        let ids: Vec<u16> = self
            .battle_monster_slots()
            .into_iter()
            .map(|(_, id, _)| id)
            .collect();
        let slot = usize::from(self.engine_slot_of_retail_category(category));
        let Some(id) = self.actors.get(slot).and_then(|a| a.battle_monster_id) else {
            return 7;
        };
        crate::world::monster_sound_category(&ids, id)
    }

    /// The move-FX streak block the effect script's terminator installs -
    /// retail's `ctx[+0x1014]` / `+0x6C6` / `+0x24E` / `+0x1144` quartet.
    /// The render layer projects the afterimage streak from it; `is_armed()`
    /// is `false` until a terminator has run.
    pub fn move_fx_streak(&self) -> legaia_engine_effects::action_effect_script::MoveFxStreak {
        self.casting.move_fx_streak
    }

    /// History-ring slots per retail battle frame. Retail's ring takes one
    /// slot a battle frame and the walk reads slot `depth` itself, slot 0
    /// the live frame (`+0x1FB + s0`, `+0x4C + 8 * s0`, `+0x17A + 2 * s0`,
    /// `FUN_80049348` `0x80049454..0x800494A0`). The port's ring takes a
    /// slot each anim pass: one a vsync on the per-vsync cadence, so a ghost
    /// `depth` battle frames back is `depth * frame_step` slots back; one a
    /// battle frame on retail's cadence.
    pub fn ghost_ring_slots_per_frame(&self) -> usize {
        if self.toggles.battle_sm_frame_cadence {
            1
        } else {
            usize::from(self.clock.frame_step.max(1))
        }
    }

    /// Whether the after-image walk treats actor `i` as a monster seat: its
    /// category `+0x5A` is `3` or more (`sltiu v0,s3,0x3` at `0x8004938C`),
    /// which doubles the ring depths (`0x8004941C..0x80049428`) and takes the
    /// monster's ghost colour. The summoned creature stands in category `7`,
    /// so it walks as a monster although it is none.
    pub fn battle_seat_walks_as_monster(&self, i: usize) -> bool {
        self.actors
            .get(i)
            .is_some_and(|a| a.battle_monster_id.is_some())
            || self.casting.summon_actor_slot == Some(i as u8)
    }

    /// Close the ghost walk's slot for `depth` battle frames back (its
    /// ring-id gate fails): the capture's walk drew no ghost there - the art
    /// had not committed that far back on retail's clock - so the replay
    /// draws none either. No-op past the history. A debug seam beside
    /// [`Self::seat_battle_ghost_ring`].
    pub fn close_battle_ghost_ring(&mut self, slot: usize, depth: usize) {
        let at = self.ghost_ring_slots_per_frame() * depth;
        if let Some(f) = self
            .actors
            .get_mut(slot)
            .and_then(|a| a.battle_pose_history.get_mut(at))
        {
            f.ghost_eligible = false;
        }
    }

    /// Stand one after-image ghost where a capture's history ring holds it:
    /// the pose-history slot the ghost walk reads for `depth` battle frames
    /// back (`legaia_engine_world_views::battle_draws::battle_ghost_draws`) becomes the actor's playing clip
    /// posed at `cursor` (12.4 sixteenths) on the ground pair `pos`
    /// (`[x, z]`), ghost-eligible. Retail's ring keeps, per battle frame,
    /// the cursor `+0x17A`, the live pair `+0x4C` and the ring id `+0x1FB`
    /// the walk `FUN_80049348` re-poses each ghost from; a replay's ring is
    /// the replay's own clock - another frame step, another strike tick -
    /// so its ghosts stand at other keyframes than the capture's.
    ///
    /// `false` (nothing written) when the actor has no playing clip or no
    /// history to seat into. A debug seam: the retail-comparison image
    /// child is its caller.
    pub fn seat_battle_ghost_ring(
        &mut self,
        slot: usize,
        depth: usize,
        cursor: u16,
        pos: [i32; 2],
    ) -> bool {
        let at = self.ghost_ring_slots_per_frame() * depth;
        let Some(actor) = self.actors.get_mut(slot) else {
            return false;
        };
        let Some(player) = actor.battle_animation.as_ref() else {
            return false;
        };
        let Some(template) = actor
            .battle_pose_history
            .get(at)
            .or_else(|| actor.battle_pose_history.back())
            .cloned()
        else {
            return false;
        };
        let mut seated = player.clone();
        let pose = seated.seat_cursor(cursor);
        let morphs = super::battle_anim::clip_morph_weights(
            &seated,
            actor.battle_clip_morphs.as_deref(),
            seated.cursor_sixteenths(),
        );
        let frame = crate::world::BattleGhostFrame {
            last_key: seated.last_key(),
            ring_cursor: seated.ring_cursor(),
            morphs,
            pose,
            pos: [pos[0], template.pos[1], pos[1]],
            ghost_eligible: true,
            clip_key: player.attach_key(),
            variant_track: player.variant_track(),
            frame: (cursor >> 4) as i16,
        };
        let hist = &mut actor.battle_pose_history;
        while hist.len() <= at {
            hist.push_back(template.clone());
        }
        hist[at] = frame;
        true
    }

    /// Arm the retail **impact tint triple** on `target`: `+0x04 = impact
    /// table[selector - 1]`, `+0x21F = selector`, `+0x0C = 0x1000` - the
    /// writes both impact arms perform when a hit lands. The melee / arts
    /// routine `FUN_801EC3E4` (`0x801EE3D4..0x801EE43C`) reads the selector
    /// off the acting actor's action record `+0x7A`
    /// ([`legaia_engine_battle::battle_anim::MonsterAnimPlayer::impact_class`]) and gates it
    /// `0 < sel < 6` (`sltiu v0,v0,0x6` at `0x801EE3E0` - a class past the
    /// table skips all three writes; callers apply that gate, see
    /// [`legaia_engine_battle::move_power::IMPACT_CLASS_LIMIT`]). The monster special-attack arm
    /// `FUN_801E09F8` (`0x801E15AC..0x801E15EC`, at each arm's impact phase)
    /// reads the move-power record's `+0x0A` and stamps unguarded (its
    /// selector ladder ends at `5`, so that byte never carries a `6`); a
    /// zero selector arms nothing in either (`beq v0,zero` past the writes).
    /// The `+0x7A` byte is the hit routine's whole **status / impact
    /// selector**, and the disc does carry `6` on it (the melee-path Curse
    /// arm at `0x801EE690`: a 1-in-4 `+0x16E |= 0x1000` roll and no tint) -
    /// that is what the `sltiu` gate is for. A selector past the table
    /// with no gate leaves the colour word alone here.
    ///
    /// The tint then decays through [`Self::tick_battle_impact_fx`]'s
    /// presentation SM (`FUN_80050120` arm 0): colour eases to neutral, the
    /// blend drains, the selector retires. Retail captures of the armed
    /// state: `battle_gimard_tail_fire_a` / `_b` (Vahn at `+0x21F = 1`,
    /// `+0x0C = 0x1000`, the red word eight lane-units apart between the two
    /// frames).
    // PORT: FUN_801EC3E4 (the `+0x7A` impact-tint arm only; the damage /
    // status body is the battle loop's)
    // REF: FUN_801E09F8 (the move-power sibling arm - same three writes)
    pub fn arm_impact_tint(&mut self, target: usize, selector: u8) {
        if selector == 0 {
            return;
        }
        let word = self
            .tables
            .move_power
            .as_ref()
            .and_then(|t| t.impact_table())
            .and_then(|t| t.get(usize::from(selector - 1)).copied());
        let Some(a) = self.actors.get_mut(target) else {
            return;
        };
        if let Some(word) = word {
            a.battle.render_color = word;
        }
        a.battle.impact_state = selector;
        a.battle.render_blend = legaia_engine_battle_vm::battle_formulas::TINT_BLEND_FULL;
    }

    /// Per-frame **battle ambient ramp**: the trailing block of
    /// `FUN_80050120` (`0x800505B0..0x8005083C`). The packed base
    /// `ctx[+0x890]` steps down while the summon close-up holds
    /// `ctx[+0x243]` and back up while it is clear
    /// (`legaia_engine_battle_vm::battle_ground_grid::ambient_base_step`), and the
    /// pass stores the base the grid's near and far colours derive from
    /// unless it skips on the floor. One call per vsync, so `dt = 1`.
    // PORT: FUN_80050120 (the trailing ambient / far-colour block; the
    // backdrop pair's `+0x78` / `+0x56` ramp is not modelled)
    pub(crate) fn tick_battle_ambient(&mut self) {
        use legaia_engine_battle_vm::battle_ground_grid as grid;
        if self.mode != SceneMode::Battle {
            return;
        }
        // The frame driver calls `FUN_80050120` once a pass with the frame
        // step as its `dt` (`jal 0x80050120` at `0x8004712C`): on retail's
        // cadence the ramps move on the pass tick by the step and hold
        // between (`World::battle_anim_pass_vsyncs`).
        let mut dt = self.battle.anim_pass_vsyncs;
        if dt == 0 {
            return;
        }
        // The entry sweep's opening passes run on their own step, the stage
        // loader's among them (`BattleCamera::entry_sweep_opening_step`):
        // `s5_tetsu_battle`'s 43 units of ramp at counter `0xAF` are one on
        // the loader's pass at `0x84` and the 42 from `0x85`.
        if let Some(step) = self
            .battle
            .camera
            .as_ref()
            .and_then(|c| c.entry_sweep_opening_step())
        {
            dt = step;
        }
        // The stage loader `FUN_800513F0` seeds the floor (`0x80051C84`) on
        // the frame driver's first pass at entry counter `0x84` or more
        // (`0x80046F04` / `0x80046F74`) and the ramp below runs later in that
        // same pass. Until then the fight has no stage to colour: the floor
        // holds, so the fade-in starts four counter units into the sweep -
        // `s5_tetsu_battle`, at counter `0xAF`, holds base `0x76`, 43 units
        // of ramp. The camera reads here as last tick left it, which is the
        // counter the retail pass tests before its own advance; no camera
        // yet is the flip tick, before the driver's first sweep pass.
        if self.battle.stage_registration_pending {
            match self.battle.camera.as_ref().map(|c| c.entry_sweep_counter()) {
                None => return,
                Some(Some(c)) if c < ENTRY_STAGE_LOAD_COUNTER => return,
                _ => {
                    self.battle.stage_registration_pending = false;
                    self.battle_ctx.ambient_base = grid::AMBIENT_BASE_FLOOR;
                    self.run_battle_stage_load();
                }
            }
        }
        let ctx = &mut self.battle_ctx;
        let latch = self
            .battle
            .ambient_latch_hold
            .take()
            .unwrap_or(ctx.gauge_rearm_latch);
        ctx.ambient_base = grid::ambient_base_step(ctx.ambient_base, latch != 0, dt);
        let rgb = grid::ambient_base_rgb(ctx.ambient_base);
        // `ctx[+0x278]` is one retail byte the port carries in two places:
        // the summon band's own `summon_staging_a` (set at `0x32 -> 0x33`,
        // `0x801E49F8`; cleared at the `0x34` exit) and the slot-B module's
        // scratch copy from `0x35` on. The band's `1` is what freezes the
        // ambient once the base reaches the floor through `0x33` / `0x34`.
        let ctx_278 = ctx.summon_staging_a | self.casting.module_ctx_278;
        // The backdrop pair's own ramp runs ahead of the ambient one in the
        // same pass (`0x80050600..0x80050714`), on the same two bytes.
        self.battle.backdrop_cue = grid::backdrop_cue_step(
            self.battle.backdrop_cue,
            latch,
            ctx_278,
            self.battle.stage_outdoor,
            dt,
        );
        let skipped = grid::ambient_store_skipped(rgb, latch, ctx_278);
        if !skipped {
            self.battle.ambient_stored = rgb;
        }
        // The same branch sets or clears the grid's draw gate, bit 3 of
        // `0x1F800394`.
        self.battle.ground_grid_drawn = !skipped;
        // The pass's tail (`0x80050840..0x800508B4`): with the backdrop pair
        // at its full weight, the gate just cleared and `ctx[+0x243] == 2`,
        // it arms the screen wash `FUN_8004695C(0x141414)`. A Super Art's
        // solo clip holds the latch at `2`, so its black-stage frames build
        // on the page before, drained by the wash: the numeral and the
        // flares the frame before drew stay on screen, fading.
        self.battle.art_wash_armed = self.battle.backdrop_cue == grid::BACKDROP_CUE_FULL
            && skipped
            && latch == 2
            && !Self::art_wash_probe_off();
    }

    /// The stage loader's presentation stores, on the frame driver's
    /// stage-load pass (`FUN_80046A20`, `0x80046F30..0x80046F78`).
    ///
    /// - **Entry fade.** The driver kills battle init's held fade
    ///   (`lw v0,0xa28(gp)` / `ori v1,v1,0x8` at `0x80046F50..0x80046F64`)
    ///   and the loader spawns its replacement (`0x80051C98..0x80051D2C`):
    ///   template kind `1` when the intro left the screen white
    ///   (`_DAT_8007B8FC`, cleared at `0x80051D44`) or `2`, a `0x14`-frame
    ///   ramp from `0xFF` to `0`, no delay, hold `1`, id `1`. Kind `1` is
    ///   `B + F`, so the fight fades in from white; kind `2` from black.
    /// - **The arrival's hidden boss.** For formation `0xB5` (the evolved
    ///   Cort) the loader blanks actor-table slot 3 (`0x801C937C`): colour
    ///   word `+0x04 = 0` and `+0x21C = 0xFF` (`0x80051990..0x800519BC`),
    ///   the hide PROT 0968's phase 1 lifts when it drops him in.
    ///
    /// REF: FUN_800513F0, FUN_80046A20
    pub(in crate::world) fn run_battle_stage_load(&mut self) {
        let kind = if self.battle.entry_fade_white { 1 } else { 2 };
        self.battle.entry_fade_white = false;
        let fade = legaia_engine_system::fade::FadeState::load(
            &legaia_engine_system::fade::FadeTemplate {
                kind,
                duration: BATTLE_ENTRY_FADE_FRAMES,
                start_rgb: [0xFF; 3],
                end_rgb: [0; 3],
                mode: [0, 1, BATTLE_ENTRY_FADE_ID],
            },
        );
        // The new actor first ticks on the pass after its spawn. Both
        // PCSX-Redux openings hold the block 18 units in at counter `0x97`,
        // which is the passes from `0x85` alone (six on a step of `3`, nine
        // on a step of `2`): the loader's own pass leaves the counter there.
        self.battle.entry_fade = Some(fade);
        // The loader seats every occupied slot's colour word: the party's
        // neutral (`0x800515F4`), each monster's half-lit
        // `MONSTER_SEAT_LANES` (`0x80051874`). The tint pass's decay arm
        // then eases the monsters up to neutral; a word left at zero eased
        // every body up from black over twice that span.
        // PORT: FUN_800513F0 (the `+0x04` stamps)
        if std::env::var_os("LEGAIA_DIAG_S4_NO_SEAT_LANES").is_none() {
            use legaia_engine_battle_vm::battle_formulas::{MONSTER_SEAT_LANES, TINT_NEUTRAL};
            let party = usize::from(self.party.party_count);
            for (i, a) in self.actors.iter_mut().enumerate() {
                if !a.active || a.battle.render_flag != 0 {
                    continue;
                }
                if i < party && a.battle_monster_id.is_none() {
                    a.battle.render_color = TINT_NEUTRAL;
                } else if a.battle_monster_id.is_some() && i < party + 5 {
                    a.battle.render_color = MONSTER_SEAT_LANES;
                }
            }
        }
        let first = self
            .actors
            .get(usize::from(self.party.party_count.clamp(1, 3)))
            .and_then(|a| a.battle_monster_id);
        if first == Some(ARRIVAL_HIDDEN_MONSTER)
            && let Some(idx) = self.retail_table_actor(3)
        {
            let b = &mut self.actors[idx].battle;
            b.render_color = 0;
            b.render_flag = legaia_engine_battle_vm::battle_target_group::RENDER_FLAG_HIDDEN;
        }
    }

    /// The battle's entry fade as a full-screen quad, in
    /// [`World::screen_fade_draw`]'s form: battle init's held fade until
    /// the stage loads (`FUN_80055B6C`, `0x80055F2C..0x80055F8C`: kind `1`
    /// on a white intro tail else `2`, `0xFF` held, hold `-1`, id `1` - a
    /// white or a black screen), then the loader's fade-in
    /// ([`Self::run_battle_stage_load`]). `None` once that has run out.
    ///
    /// REF: FUN_80055B6C
    pub fn battle_entry_fade_draw(&self) -> Option<(u32, u8, u32)> {
        if self.mode != SceneMode::Battle {
            return None;
        }
        if self.battle.stage_registration_pending {
            let abr = if self.battle.entry_fade_white { 1 } else { 2 };
            return Some((0x00FF_FFFF, abr, BATTLE_ENTRY_FADE_ID as u32));
        }
        let f = self.battle.entry_fade.as_ref()?;
        if !f.visible() {
            return None;
        }
        let [r, g, b] = f.rgb();
        Some((
            (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b),
            f.abr(),
            f.ot_layer().into(),
        ))
    }

    /// Whether the ground grid is on the screen this frame: retail's grid is
    /// drawn by `FUN_80026CE4`, which `FUN_8001D058` skips while bit 3 of
    /// `0x1F800394` is clear (`World::tick_battle_ambient`). Both battle
    /// hosts gate their grid draw on it.
    pub fn battle_ground_grid_drawn(&self) -> bool {
        self.battle.ground_grid_drawn
    }

    /// Where the ground grid stands this frame, raw battle units off the
    /// world origin as `(x, y, z)`: the draw pose's focus rounded up to a
    /// whole cell along X and Z and the focus height along Y, the
    /// translation retail's render pass gives the grid alone
    /// (`battle_ground_grid::grid_focus_shift`). Both battle hosts draw the
    /// grid under it. At the GTE's precision it carries the part of a unit
    /// that stands the grid on the translation word that pass loads
    /// (`psx_camera::gte_shift_for_own_matrix`).
    pub fn battle_ground_grid_shift(&self) -> [f32; 3] {
        let pose = self.battle_draw_pose();
        let (x, y, z) = legaia_engine_battle_vm::battle_ground_grid::grid_focus_shift(pose.focus);
        legaia_engine_camera::psx_camera::gte_shift_for_own_matrix(
            [pose.pitch, pose.yaw, pose.roll].map(|u| u / 4096.0 * std::f32::consts::TAU),
            pose.tr,
            pose.focus,
            legaia_engine_camera::projection::BATTLE_WORLD_SCALE as i32,
            [x, y, z],
        )
    }

    /// The cells of the `GRID_CELLS`-square ground grid the emitter draws
    /// this frame under the draw pose: its two culls
    /// (`battle_ground_grid::cell_mask_shifted`) over the cells standing at
    /// the focus shift. `extra` is the widescreen stage
    /// widening (`widescreen::stage_extra`), `0` at 4:3. The battle hosts'
    /// PSX-mode grid mask.
    pub fn battle_ground_cell_mask(&self, extra: i16) -> Vec<bool> {
        use legaia_engine_battle_vm::battle_ground_grid as grid;
        let cells = legaia_scene_formats::battle_backdrop::GRID_CELLS as i16;
        let pose = self.battle_draw_pose();
        grid::cell_mask_shifted(
            &pose,
            legaia_engine_camera::projection::BATTLE_WORLD_SCALE,
            cells,
            cells,
            extra,
            grid::grid_focus_shift(pose.focus),
        )
    }

    /// Whether the GPU dithers this frame's draws.
    ///
    /// The dither enable is a bit of the GPU's draw mode. The frame opens on
    /// the game's dither word (`_DAT_8007BA66`, `World::toggles.draw_dither`,
    /// which the frame driver copies into the draw environment), and two
    /// draws of a battle frame link draw-mode packets that move it:
    ///
    /// - **The armed wash.** The drain `FUN_80046978` draws it through the
    ///   fade quad `FUN_80024EE4` in the farthest bucket (`jal` at
    ///   `0x80046A08`, layer `ctx[+0x92] - 1`, ABR `2`), and that routine
    ///   links `SetDrawMode(dfe 0, dtd 0, (abr << 5) | 0xE)` ahead of its
    ///   quad (`clear a1` / `move a2,a1` / `jal 0x80059010` at
    ///   `0x80024FAC..0x80024FCC`). Everything the frame draws after it is
    ///   undithered.
    /// - **The ground grid.** `FUN_80026CE4` brackets the grid in mode `0x15`
    ///   with two more (`0x80026DB8`, `0x80026E04`, bucket `0x3FEC >> shift`):
    ///   `dtd = 1` ahead of the grid, the game's word behind it for the rest
    ///   of the frame. `FUN_8001D058` skips the whole routine while bit 3 of
    ///   `0x1F800394` is clear ([`Self::battle_ground_grid_drawn`]).
    ///
    /// So a frame that arms the wash with the grid's gate closed is drawn
    /// with no dither at all: Ozma's arms 16 on, the additive fans over the
    /// black stage.
    ///
    /// **The overworld** draws with no dither either. Its sky band
    /// `FUN_801F73E4` links its sprites' page in the farthest bucket through
    /// `SetDrawMode(dfe 0, dtd 0, 0x98)` (`clear a1` / `clear a2` / `li a3,0x98`
    /// / `jal 0x80059010` at `0x801F75BC..0x801F75E0`), and nothing sets the
    /// bit again before the HUD: every continent frame, the walk and a
    /// timeline shot alike. Everywhere else the game's word decides alone.
    ///
    /// REF: FUN_80046978, FUN_80024EE4, FUN_80026CE4, FUN_8001D058, FUN_801F73E4
    pub fn frame_dither(&self) -> bool {
        self.toggles.draw_dither
            && !self.shows_overworld()
            && (self.mode != SceneMode::Battle
                || self.battle.ground_grid_drawn
                || self.cast_armed_wash().is_none())
    }

    /// The farthest ordering-table entry this frame draws undithered
    /// behind a draw-mode packet linked part of the way down the table, or
    /// `None`: everything from entry `0` through it is written with no
    /// dither, the farther entries on [`Self::frame_dither`].
    ///
    /// `SetDrawMode` (`FUN_80059010`) links its packet with `AddPrim`, at the
    /// head of its entry, so the entry's own primitives draw after it, and
    /// nothing nearer in a battle frame raises the bit again (the ground
    /// grid's pair brackets the far bucket only). Two callers link one with
    /// `dtd 0` there:
    ///
    /// - **PROT 0948's beam builder** (`FUN_801F726C`, arm 3 of Cross Beam,
    ///   every tick it runs) ends with `SetDrawMode(0, 0, 0x20)` at entries
    ///   `2` and `0x400` (`clear a1` / `move a2,a1` / `li a3,0x20` /
    ///   `jal 0x80059010` at `0x801F846C..0x801F8488` and
    ///   `0x801F84A0..0x801F84BC`, linked through `jal 0x8003D2C4` with
    ///   `ot + 0x8` and `ot + 0x1000`): the beams and the whole scene nearer
    ///   than entry `0x400` draw undithered, the far backdrop and the grid
    ///   dithered.
    /// - **PROT 0916's light bands** (Aluru's blast, arms `0x11..=0x13`) end
    ///   with `SetDrawMode(0, 0, 0x3F)` at the bands' own entry, the framing
    ///   depth over eight (`clear a1` / `move a2,a1` / `li a3,0x3f` /
    ///   `jal 0x80059010` at `0x801F810C..0x801F8128` and
    ///   `0x801F84F4..0x801F8510`, linked at `ctx[+0x6D0] >> 3` through
    ///   `jal 0x8003D2C4`): the bands and everything nearer draw undithered.
    /// - **A fade quad** (`FUN_80024EE4`) links `SetDrawMode(0, 0, abr << 5 | 0xE)`
    ///   at its quad's entry, its layer (`0x80024FAC..0x80024FDC`), so a
    ///   scene fade (Cross Beam's subtractive wash at `0x80`) undithers
    ///   everything nearer than it.
    ///
    /// A fade at a chrome layer (below `screen_prim::CHROME_OT_BUCKETS`:
    /// the summon band's flashes at `1`) cuts nothing the port draws by the
    /// frame's word: every packet the chrome links there brings a draw mode
    /// of its own. A frame [`Self::frame_dither`] already draws undithered
    /// has no cut.
    ///
    /// **A Baka Fighter duel** has the cabinet's own
    /// ([`BakaFight::dither_cut`](legaia_engine_minigames::baka_fighter::BakaFight::dither_cut)).
    ///
    /// REF: FUN_801F726C, FUN_80024EE4, FUN_80059010, overlay_summon_aluru_0916_801f69f8
    pub fn dither_cut(&self) -> Option<u32> {
        if let (SceneMode::BakaFighter, true) = (self.mode, self.frame_dither()) {
            return self.minigames.baka_fighter.as_ref()?.dither_cut();
        }
        if self.mode != SceneMode::Battle || !self.frame_dither() {
            return None;
        }
        let beam = self
            .cross_beam_draw()
            .map(|_| legaia_render_kernels::cast_beam::CROSS_BEAM_BODY_OT);
        let bands = self.aluru_band_draw().map(|_| {
            legaia_render_kernels::cast_aluru::aluru_band_entry(self.battle.camera_frame_height)
        });
        let fades = self
            .screen_fade_draws()
            .into_iter()
            .map(|(_, _, ot)| ot)
            .filter(|&ot| ot >= legaia_render_kernels::screen_prim::CHROME_OT_BUCKETS);
        beam.into_iter().chain(bands).chain(fades).max()
    }

    /// The backdrop pair's depth-cue weight this frame, `1.0 = 0x1000`, or
    /// `None` when `FUN_80050120` has taken the pair off the draw (a weight
    /// of exactly `0x1000` switches `+0x56` to `0`, `0x80050850..0x80050880`).
    /// The pull is toward black: the records' colour word `+0x74` is `0`.
    /// Both battle hosts cue their backdrop draw with it. The weight is the
    /// prims' `IR0` with its low bit raised
    /// (`battle_ground_grid::backdrop_draw_ir0`), so a pair at rest reads
    /// `1 / 4096`, never `0`.
    pub fn battle_backdrop_cue(&self) -> Option<f32> {
        let w = self.battle.backdrop_cue;
        (w != legaia_engine_battle_vm::battle_ground_grid::BACKDROP_CUE_FULL).then(|| {
            f32::from(legaia_engine_battle_vm::battle_ground_grid::backdrop_draw_ir0(w)) / 4096.0
        })
    }

    /// Capture alignment (never in play): stand the backdrop pair's
    /// depth-cue weight on a capture's word (the records' `+0x78`).
    pub fn seat_battle_backdrop_cue(&mut self, weight: u16) {
        self.battle.backdrop_cue = weight;
    }

    /// Capture alignment (never in play): stand the battle on a displayed
    /// frame drawn before the solo commit that raised `ctx[+0x243]`. That
    /// commit's `FUN_8004E13C` writes the latch and the bystander dim in one
    /// call (`sb v0,0x21c(v1)` at `0x8004E1B8`, `sb s0,0x243(v0)` at
    /// `0x8004E2C0`), so the frame on screen had neither: the latch reads
    /// down and every dimmed bystander reads `+0x21C == 0`. The flag is not
    /// only the tint SM's arm: the tint pass inverts an outdoor stage's far
    /// grey only on a body whose `+0x21C` is `0` (`lbu v0,0x21c(s1)` at
    /// `0x8004ABB8`).
    pub fn seat_battle_displayed_precommit(&mut self) {
        use legaia_engine_battle_vm::battle_formulas::STATE_DIM;
        self.battle_ctx.gauge_rearm_latch = 0;
        for a in &mut self.actors {
            if a.active && a.battle.render_flag == STATE_DIM {
                a.battle.render_flag = 0;
            }
        }
    }

    /// The battle ambient base the ground grid is coloured from this frame,
    /// 8 bits a channel: near colour `battle_ground_grid::battle_ambient_colour`
    /// of it, far colour `battle_ground_grid::grid_far_colour` of it. Settles
    /// on `0x80` and dims toward `0x20` through a summon close-up.
    pub fn battle_ambient_base(&self) -> [u8; 3] {
        self.battle.ambient_stored
    }

    /// Per-frame **presentation tint + impact freeze** maintenance: the
    /// per-actor arms of `FUN_80050120` (kernel
    /// `legaia_engine_battle_vm::battle_formulas::tint_sm_step`) followed by
    /// `FUN_8004CE2C` pass 2's per-clip impact arms (kernel
    /// `legaia_engine_battle_vm::battle_impact_fx`).
    ///
    /// The SM runs on every seated battle actor and dispatches on the
    /// render flag `+0x21C` exactly as retail's jump table does: `0` eases
    /// the colour word to neutral, then drains the `+0x0C` blend, then
    /// retires the `+0x21F` selector (one phase per frame, in that order);
    /// `1`/`3`/`4`/`6..=10` ease toward their fixed colours with the full
    /// blend stamped; `2` runs the defeat / capture fade; `5` and every
    /// out-of-table value (the cursor's `200`, the summon-hide `0xFF`)
    /// leave the words alone. The ease is unconditional on flag `0` -
    /// retail has no "was it armed" test, so a colour word any writer left
    /// off-neutral (the retired target cursor's dim word included) eases
    /// back at the same rate.
    ///
    /// Runs before the per-clip arms so an in-window arm's rewrite owns the
    /// frame - the retail order (`FUN_80046A20` calls `FUN_8004CE2C`, then
    /// the presentation tick, then the next frame's arms re-stamp).
    // PORT: FUN_8004CE2C (pass 2 - per-clip impact arms; pass 4 is
    // `legaia_engine_battle::battle_status_clut`)
    // REF: FUN_80050120 (the per-actor arms, ported as `tint_sm_step`; this is
    // the per-frame walk over the actor table that drives them)
    /// The defeat fade's **sink** (`FUN_80050120` arm 2,
    /// `0x80050360..0x800504A8`): a monster seat (`3..=6`) fading out on
    /// render flag `2` sinks into the stage floor, `+0x36 += (size_class *
    /// dt) >> 2` a battle frame - `size_class` the record's `+0x1F` - while
    /// its node colour (`node[+0x74]`; the port reads its fading colour
    /// word) is non-zero. Gated off by a Seru absorb staged for the action
    /// (`ctx[+0x269]`, which raises the body for the absorb instead), a
    /// captured actor (`+0x225`) and a scripted fight (`ctx[+0x287]`) whose
    /// formation carries no second monster (`gp+0x9F5` = `0x8007BD0D` zero;
    /// the port reads "more than one monster seated").
    ///
    /// That last gate is also the one that raises the **lone-monster defeat
    /// latch** `ctx[+0x288]` (`sb s4,0x288(v1)`, `s4 = 1`, at `0x800504E8`):
    /// the scripted lone monster dies in place instead of sinking, and the
    /// latch is what lets the action SM's state-`0x20` reaction hold out
    /// without waiting for its fade (`BattleActionCtx::lone_defeat_latch`).
    ///
    /// The post-strike death re-frame forks on the height this moves
    /// (`target[+0x36] != 0` takes the ramped shot):
    /// `player_steal_skeleton_banner` reads its killed skeleton `183` down.
    ///
    /// The pass also runs the sustained-cue teardown for every fading seat,
    /// ahead of those gates (`0x8005040C`).
    ///
    /// PORT: FUN_80050120 (arm 2's monster sink and its `ctx[+0x288]` latch)
    pub(in crate::world) fn tick_battle_defeat_sink(&mut self) {
        // One sink step a battle frame: the pass multiplies the size by the
        // frame step before the shift (`mult v1,v0` over `0x1F800393`,
        // `sra 2`, `0x80050480..0x800504A0`), so a step-`2` frame sinks
        // `(22 * 2) >> 2 = 11`, not two vsyncs of `22 >> 2 = 5`.
        let frame = self.battle_frame_id();
        if self.battle.defeat_sink_frame == Some(frame) {
            return;
        }
        self.battle.defeat_sink_frame = Some(frame);
        // The block's gate is the node's word `+0x74` (`0x80050368..
        // 0x8005037C`), as the last draw stored it, and not the lanes this
        // pass just stepped: the pass that spends them still sinks. Cort's
        // two fades sink `569` and `68`, and his form change draws him there.
        let node_lit = |a: &Actor| {
            !a.battle_node_colour_zero
                .unwrap_or(a.battle.render_color & 0x00FF_FFFF == 0)
        };
        // The sustained-cue teardown (`jal 0x80017910` at `0x8005040C`) sits
        // ahead of every sink gate: a fading monster seat with its colour
        // word still lit releases the held sustained run each pass, absorb,
        // capture and scripted fight alike - so a looping cue the dying
        // monster keyed cannot outlive its fade.
        // REF: FUN_80017910
        let first = self.party.party_count as usize;
        let fading = (first..(first + 4).min(self.actors.len())).any(|slot| {
            let a = &self.actors[slot];
            a.active
                && a.battle_monster_id.is_some()
                && a.battle.render_flag
                    == legaia_engine_battle_vm::battle_formulas::STATE_DEFEAT_FADE
                && node_lit(a)
        });
        if fading {
            // The Jette count opens the block (`0x80050384..0x80050408`),
            // ahead of the teardown.
            self.apply_jette_count();
            self.audio.sfx_ring_ops.push(SfxRingOp::ReleaseSustained);
        }
        let step = i32::from(self.battle.frame_clock.step.max(1));
        // A scripted fight (`ctx[+0x287]`) whose formation's second cell
        // `gp+0x9F5` is empty (`0x80050444..0x8005045C`, `0x800504C4..
        // 0x800504DC`).
        let lone_scripted =
            self.battle_ctx.scripted_fight != 0 && self.battle_formation_cell(1) == 0;
        let absorbing = self.battle_ctx.absorbed_seru != 0;
        for slot in first..(first + 4).min(self.actors.len()) {
            let a = &self.actors[slot];
            if !a.active
                || a.battle_monster_id.is_none()
                || a.battle.render_flag
                    != legaia_engine_battle_vm::battle_formulas::STATE_DEFEAT_FADE
                || !node_lit(a)
            {
                continue;
            }
            if lone_scripted {
                // `0x80050454..0x8005045C` skips the sink; `0x800504BC..
                // 0x800504E8` raises the latch - also behind a staged Seru
                // absorb (`ctx[+0x269]`, `0x80050424`) or a capture
                // (`+0x225`, `0x80050434`), whose branches land on the latch
                // test rather than past it.
                self.battle_ctx.lone_defeat_latch = 1;
                continue;
            }
            if absorbing || a.battle.capture_state != 0 {
                continue;
            }
            // `(size * dt) >> 2` a battle frame of `dt` vsyncs.
            let sink = ((i32::from(self.battle_size_class_of(slot as u8)) * step) >> 2) as i16;
            let a = &mut self.actors[slot];
            a.move_state.world_y = a.move_state.world_y.wrapping_add(sink);
            // `sh s4,0x42(a0)` at `0x800504AC`, beside the height store: the
            // sinking body draws clipped at the floor from here on
            // (`legaia_engine_world_views::battle_draws::battle_actor_floor_clip`).
            a.battle.floor_clip = true;
        }
    }

    /// The burning-body emitter at the tail of the anim decode
    /// `FUN_8004998C` (`0x8004A5FC..0x8004A8D8`): every body with a non-zero
    /// `+0x21F` selector spawns one effect-pool sprite per `0x10` of the
    /// frame's accumulator `ctx[+0x328]`, at a random object of its current
    /// pose jittered by its size - the fire a red selector-`1` body sheds
    /// ([`vm::battle_impact_fx::burn_effect`]): PROT 0903's arm-9 Gimard
    /// (`gimard_burning_attack` holds two of its effect-`0x0B` puffs at the
    /// creature's mouth) and a Tail-Fire-struck party member.
    ///
    /// The accumulator is the frame driver's: low nibble kept, `+8` a vsync
    /// (`FUN_80046A20`, `0x8004713C..0x80047160`, `DAT_1F800393 << 3` a
    /// frame); `add` is that gain since the last call.
    ///
    /// Selector `2`'s puff also rumbles the controller, behind the Battles
    /// vibration row (`0x8004A838..0x8004A8BC`): two more `rand()` draws,
    /// only while the row is on, give the pulse and level words
    /// ([`legaia_engine_system::rumble::burning_body_write`]).
    ///
    /// PORT: FUN_8004998C (`0x8004A5FC..0x8004A8D8`, the selector emit loop)
    pub(in crate::world) fn emit_battle_burn_sprites(&mut self, add: u16) {
        use legaia_engine_battle_vm::battle_impact_fx as ifx;
        let acc = (self.battle.burn_emit_accum & 0xF) + add;
        self.battle.burn_emit_accum = acc;
        let emits = acc / ifx::BURN_EMIT_QUANTUM;
        if emits == 0 {
            return;
        }
        let pose = (self.battle.camera.is_some() || self.battle.stage_camera.is_some())
            .then(|| self.battle_cam_pose());
        for i in 0..self.actors.len() {
            self.emit_burn_sprites_of(i, emits, pose.as_ref());
        }
    }

    /// The seat pass's share of [`Self::emit_battle_burn_sprites`] for a
    /// creature the host seats after the pass's draw has shed its puffs.
    /// Retail's installer builds the node inside the module's call, the seat
    /// arm stores its selector behind it (PROT 0904's arm 4, `+0x21F = 2` at
    /// `0x801F6EDC`), and the same frame's draw decode reaches the new body:
    /// a `0x82` recording draws the first two sparks' words on the seat's
    /// frame. The count is the pass's own, off the accumulator the pass's
    /// emit left.
    pub(in crate::world) fn emit_seat_pass_burn_sprites(&mut self, slot: usize) {
        use legaia_engine_battle_vm::battle_impact_fx as ifx;
        let emits = self.battle.burn_emit_accum / ifx::BURN_EMIT_QUANTUM;
        if emits == 0 {
            return;
        }
        let pose = (self.battle.camera.is_some() || self.battle.stage_camera.is_some())
            .then(|| self.battle_cam_pose());
        self.emit_burn_sprites_of(slot, emits, pose.as_ref());
    }

    /// One body's pass through the emit loop: `emits` puffs off actor `i`.
    fn emit_burn_sprites_of(
        &mut self,
        i: usize,
        emits: u16,
        pose: Option<&legaia_engine_camera::projection::BattleCamPose>,
    ) {
        use legaia_engine_battle_vm::battle_impact_fx as ifx;
        use legaia_engine_system::rotation_lut::RotationLut;
        let Some(a) = self.actors.get(i) else {
            return;
        };
        let selector = a.battle.impact_state;
        if !a.active || selector == 0 {
            return;
        }
        // `rand() % *(entry + 0x88)` (`lbu v1,0x0(s4)` / `div` at
        // `0x8004A634..0x8004A640`): the object is drawn among the
        // playing stream's own parts, not a party clip's expanded
        // equipment channels.
        let Some(objects) = crate::world::battle::stream_pose(a)
            .map(|p| p.iter().map(|(t, _)| *t).collect::<Vec<_>>())
            .filter(|o| !o.is_empty())
        else {
            return;
        };
        // The loop sits in the pose decode, which only the draw callback
        // `FUN_80048A08` reaches, and the draw tick `FUN_800480D8` calls
        // that callback only for a body it draws (`jal 0x80048A08` at
        // `0x800482E0` / `0x800482F8`): a zero colour word past the grey
        // gate returns at `0x800481E4` / `0x80048234` with no decode. So a
        // body a module hid (`+0x04 = 0`, `+0x21C = 0xFF`) sheds nothing,
        // whatever selector it still holds - Aluru's victim keeps its `2`
        // from arm `0x12` through the Done band. Nor does a body the
        // render dispatcher rejects for standing at the lens
        // (`FUN_8001ADA4`'s near reject, `0x8001AE94..0x8001AEF4`): the
        // draw tick is never reached, so PROT 0958's victim, which the
        // arm-22 cut leaves at the eye with its `+0x21F` still `1`, sheds
        // no fire across the close-up of the caster.
        let Some(plan) = self
            .battle_actor_draw_plan(
                i,
                pose,
                legaia_engine_camera::projection::BATTLE_WORLD_SCALE,
                false,
            )
            .filter(|p| p.drawn)
        else {
            return;
        };
        let a = &self.actors[i];
        let base = [
            a.move_state.world_x,
            a.move_state.world_y,
            a.move_state.world_z,
        ];
        let facing = a.battle.facing_angle;
        // The word the draw ran on: a fading body (`+0x21C == 2`) of a
        // scripted fight with no second monster is stamped `0x808080` ahead
        // of the draw callback (`sw v0,0x74(s0)` at `0x800482DC`), and `0x80`
        // is under the red floor. PROT 0903's Gimard fades that way behind
        // the hit, so against a lone boss it sheds nothing there.
        let red = plan.draw_colour as u8;
        let lut = legaia_engine_system::rotation_lut::retail_rotation_lut();
        // The draw tick runs the after-image walk `FUN_80049348` ahead of
        // the live draw, and each ghost it draws goes through the same
        // draw callback (`jal 0x80048A08` at `0x8004950C`) and so through
        // this loop, posed on its ring slot's cursor; the base stays the
        // actor's live pair `+0x34` / `+0x38` (`0x8004A648..0x8004A650`).
        // So a body with two ghosts sheds three times a live body's puffs
        // (Astral Wave's charge: six a battle frame on step `4`).
        //
        // The fire's red test reads the node's colour word `+0x74`
        // (`lbu v0,0x74(s6)` at `0x8004A7FC`), and the walk overwrites
        // that word with the ghost's own flat colour before each ghost's
        // draw (`sw v0,0x74(s1)` at `0x800493C4` / `0x800493D4`, decayed
        // `0x101010` a ghost at `0x80049520`). Every ghost base is far
        // under the `0xB0` floor (`0x50` a monster, `0x60` at most a party
        // seat), so a ghost of a selector-`1` body draws its four `rand()`
        // words and sheds no fire; only selector `2`, which tests no
        // colour, sheds from its ghosts. Rogue Flame's caster holds two
        // ghosts with selector `1` and sheds a lone body's two puffs a
        // frame (`--ghost-trace` beside `fxpool.csv`).
        let mut draws = self.battle_burn_ghost_objects(i);
        draws.push((red, objects));
        for (red, objects) in draws.iter().filter(|(_, o)| !o.is_empty()) {
            let red = *red;
            for _ in 0..emits {
                let idx = self.next_rand() as usize % objects.len();
                let rands = [
                    self.next_rand() as i32,
                    self.next_rand() as i32,
                    self.next_rand() as i32,
                ];
                let p = ifx::burn_emit_point(
                    base,
                    facing,
                    objects[idx],
                    plan.radius,
                    rands,
                    |a| lut.b(i32::from(a)),
                    |a| lut.a(i32::from(a)),
                );
                if p[1] <= 0
                    && let Some(fx) = ifx::burn_effect(selector, red)
                {
                    self.try_spawn_effect(fx, p, facing & 0xFFF);
                    if selector == 2 && !self.battle_vibration_off() {
                        let r0 = self.next_rand();
                        let r1 = self.next_rand();
                        self.rumble
                            .battle_write(legaia_engine_system::rumble::burning_body_write(r0, r1));
                    }
                }
            }
        }
    }

    /// The objects of actor `i`'s after-image ghosts this frame, in the
    /// walk's order (`FUN_80049348`, depth rising): each the stream objects'
    /// translations on the ring slot the walk re-poses the node on, paired
    /// with the red lane of the colour word the walk stores for that ghost
    /// (its base, less `0x10` a ghost drawn before it). Empty for
    /// a body with no history or under a zero colour word.
    fn battle_burn_ghost_objects(&self, i: usize) -> Vec<(u8, Vec<[i16; 3]>)> {
        use legaia_engine_battle::battle_afterimage as ai;
        let Some(actor) = self.actors.get(i) else {
            return Vec::new();
        };
        if actor.battle_pose_history.is_empty()
            || (actor.battle.render_color == 0 && actor.battle.render_flag != 0)
        {
            return Vec::new();
        }
        let per_frame = self.ghost_ring_slots_per_frame();
        let hist = &actor.battle_pose_history;
        let monster = self.battle_seat_walks_as_monster(i);
        let base = if monster {
            ai::GHOST_COLOR_MONSTER
        } else {
            *ai::GHOST_COLOR_PARTY
                .get(self.party_roster_slot(i))
                .unwrap_or(&ai::GHOST_COLOR_MONSTER)
        };
        ai::plan_ghosts(actor.battle.anim_rate.get(), monster, base, |depth| {
            depth < ai::HISTORY_DEPTH
                && hist
                    .get(per_frame * depth)
                    .is_some_and(|f| f.ghost_eligible)
        })
        .into_iter()
        .filter_map(|p| hist.get(per_frame * p.depth).map(|f| (p.color[0], f)))
        .map(|(red, f)| {
            let parts = &f.pose.bone_outputs;
            let n = usize::from(f.variant_track.stream_parts);
            let parts = if n != 0 && n < parts.len() {
                &parts[..n]
            } else {
                &parts[..]
            };
            (red, parts.iter().map(|(t, _)| *t).collect())
        })
        .collect()
    }

    /// `FUN_8004CE2C` pass 2's Jette hook (`0x8004D330..0x8004D438`,
    /// [`legaia_engine_battle_vm::battle_impact_fx::jette_shatter_hook`]):
    /// in the Jette fight, while the acting actor aims at a monster, the
    /// target's `+0x1BA` shatter word rides a triangular ramp on its own clip
    /// `2` over deformation row `2` (shrink, no push) - Jette breaks into
    /// shrinking triangles and re-forms - and is cleared once that clip is
    /// over. The pass reads the acting actor `actor_table[ctx[+0x13]]` and its
    /// `+0x1DD` target whatever the branch above it took.
    pub(in crate::world) fn tick_jette_shatter_hook(&mut self) {
        use legaia_engine_battle_vm::battle_impact_fx as ifx;
        // The node ticks ahead of this copied every `+0x1BA`.
        for a in &mut self.actors {
            a.battle.node_shatter = None;
        }
        let acting = self.battle_ctx.active_actor as usize;
        let Some(target) = self
            .actors
            .get(acting)
            .map(|a| a.battle.active_target as usize)
        else {
            return;
        };
        let Some(t) = self.actors.get(target) else {
            return;
        };
        let formation_first = self
            .battle_monster_slots()
            .into_iter()
            .find(|&(_, _, slot)| slot == 0)
            .map_or(0, |(_, id, _)| id as u8);
        let cursor = t
            .battle_animation
            .as_ref()
            .map_or(0, |p| p.cursor_sixteenths() as i16);
        let verdict = ifx::jette_shatter_hook(
            formation_first,
            t.battle_monster_id.is_some(),
            self.battle_ctx.action_state,
            // `+0x1D9`: his clip `2` is the block, which plays on the
            // reaction channel.
            t.battle_reaction_entry.unwrap_or(t.battle.current_anim),
            cursor,
        );
        match verdict {
            ifx::JetteShatter::Keep => {}
            ifx::JetteShatter::Set(v) => {
                // Row 2 of `0x8007BE60`: offset and front zero, flags 6
                // (`0x8004D394..0x8004D3B0`) - the table the field's op
                // `43 07` writes too.
                self.npcs.face_rows.insert(
                    ifx::JETTE_SHATTER_ROW,
                    crate::world::FieldFaceRow {
                        offset: [0; 4],
                        flags: ifx::JETTE_SHATTER_FLAGS,
                    },
                );
                let b = &mut self.actors[target].battle;
                b.shatter_row = Some(ifx::JETTE_SHATTER_ROW);
                b.node_shatter = Some(b.shatter);
                b.shatter = v;
            }
            ifx::JetteShatter::Clear => {
                let b = &mut self.actors[target].battle;
                b.shatter_row = Some(0);
                b.node_shatter = Some(b.shatter);
                b.shatter = 0;
            }
        }
    }

    pub(in crate::world) fn tick_battle_impact_fx(&mut self) {
        // The tag-`0x67` ribbon is a per-frame call in retail: re-derived
        // below every tick, so it drops the frame the window closes.
        self.battle.clip_ribbon = None;
        if self.mode != SceneMode::Battle {
            return;
        }
        self.clear_fled_stage();
        self.tick_battle_tint_sm(None);
        self.tick_battle_defeat_sink();
        // On retail's cadence the draw that closes the pass sheds the puffs
        // (`World::tick_battle_anim_pass`), after the advance and the walk.
        if !self.toggles.battle_sm_frame_cadence {
            self.emit_battle_burn_sprites(8);
        }
        // On retail's cadence the sweep `FUN_8004CE2C` reads the cursors the
        // pass's advance left (`World::tick_battle_anim_pass`).
        if !self.toggles.battle_sm_frame_cadence {
            self.tick_jette_shatter_hook();
            self.tick_battle_clip_arms();
        }
    }

    /// The per-actor arms of the presentation tint SM `FUN_80050120` over
    /// every seated battle actor, or over `only` (the seat pass's new
    /// creature, [`Self::seat_summon_actor`]).
    // REF: FUN_80050120 (the per-actor walk; the arms are `tint_sm_step`)
    pub(in crate::world) fn tick_battle_tint_sm(&mut self, only: Option<usize>) {
        // Passes a monster stands dead and idle before the tint pass puts it
        // into the defeat fade itself (see the stand-in below).
        const DEAD_IDLE_FADE_PASSES: u8 = 8;
        use legaia_engine_battle_vm::battle_formulas::{FadeInputs, TintWords, tint_sm_step};
        // Whether each actor's reaction channel holds its knockdown entry
        // `+0x1F1` (which is the flinch entry on an actor without one).
        // Per actor: `Some(true)` with the knockdown playing on the reaction
        // channel, and the cached knockdown entry `+0x1F1` itself.
        let knockdown: Vec<(bool, Option<u8>)> = (0..self.actors.len())
            .map(|i| {
                let entry = self.actors[i].battle_reaction_entry;
                let cached = self.battle_reaction_map(i).map(|m| m[2]);
                (entry.is_some() && entry == cached, cached)
            })
            .collect();
        let creature_seat = self.casting.summon_actor_slot.map(usize::from);
        // The frame step `DAT_1F800393` the tint pass scales its eases and
        // drains by (`FUN_80050F30`, `0x800501E4`): the vsyncs this pass
        // spans, `1` on the per-vsync cadence and from a direct call.
        let dt = self.battle.anim_pass_vsyncs.max(1);
        // A module that fades its creature stores `+0x225 = 2` beside the
        // flag (`sb v0,0x21c` / `sb v0,0x225` on seat 7), which opens arm 2's
        // gate for a clip other than the idle or knockdown: Gimard's walk
        // fades as it goes, and stops when its word reaches zero.
        let creature_fades = self
            .casting
            .summon_stager
            .as_ref()
            .and_then(|st| self.cast_module_for(st.spell_id))
            .is_some_and(|e| CREATURE_FADE_MODULES.contains(&e));
        let dim_hold = if only.is_none() {
            std::mem::take(&mut self.battle.dim_sweep_hold)
        } else {
            0
        };
        // The hides a commit lifted a pass ago, ahead of this pass's ease.
        let unhide = if only.is_none() {
            let [pending, ready] = self.battle.unhide_sweep;
            self.battle.unhide_sweep = [0, pending];
            ready
        } else {
            0
        };
        let mut stood = [false; 8];
        for (i, (a, (on_knockdown, cached_knockdown))) in
            self.actors.iter_mut().zip(knockdown).enumerate()
        {
            if only.is_some_and(|o| o != i) {
                continue;
            }
            // `+0x22C == 0` (no battle record) skips the slot.
            if !a.active {
                continue;
            }
            if i < 64
                && unhide >> i & 1 != 0
                && a.battle.render_flag
                    == legaia_engine_battle_vm::battle_target_group::RENDER_FLAG_HIDDEN
            {
                a.battle.render_flag = 0;
            }
            // Dimmed by a commit retail makes behind this pass.
            if i < 64 && dim_hold >> i & 1 != 0 {
                continue;
            }
            // Retail's party test is the seat index (`sltiu v0,s2,0x3` at
            // `0x80050250` / `0x80050330`), so the summon creature - seat 7,
            // no monster record either - is not a party seat: its defeat
            // fade ends without the party fade-done reset of `+0x1DA`.
            let party = a.battle_monster_id.is_none() && creature_seat != Some(i);
            // A monster standing dead and idle outside the defeat fade - no
            // reaction playing, state `0`, its lanes still lit - is a body the
            // death arm (`0x8004B66C`, the knockdown's natural end on HP 0)
            // never reached: a hit landed on a seat a module had frozen, a
            // seat seeded dead from retail RAM. Retail's dead monsters are
            // always in the fade by then, and every row poll in the cast band
            // waits on its lanes draining (`+0x04 == 0`), so the engine puts
            // such a body into the fade rather than let it stand lit for
            // good. It waits `DEAD_IDLE_FADE_PASSES`: a kill's HP lands
            // passes before its knockdown commits (four on Gimard's), and a
            // body put into the fade there drains to black - and stops
            // ticking on the zero colour word (`0x800474D4..0x800474E0`) -
            // before the knockdown's natural end, so the death arm and its
            // defeat cue `0x0D` never ran (the Gobu Gobu films of Gimard,
            // Iota, Barra, Slippery and Gizam, whose last arm plays the cue
            // in retail).
            let dead_idle = a.battle_monster_id.is_some()
                && a.battle.hp == 0
                && a.battle.render_flag == 0
                && a.battle_reaction.is_none()
                && a.battle.current_anim == 0
                && a.battle.capture_state == 0
                && a.battle.render_color & 0x00FF_FFFF != 0;
            // Counted in vsyncs, as it was calibrated when the sweep ran
            // once a vsync.
            a.battle_dead_idle_passes = if dead_idle {
                a.battle_dead_idle_passes.saturating_add(dt)
            } else {
                0
            };
            if a.battle_dead_idle_passes >= DEAD_IDLE_FADE_PASSES {
                a.battle.render_flag = legaia_engine_battle_vm::battle_formulas::STATE_DEFEAT_FADE;
            }
            // `+0x1D9`: the reaction channel's entry while one plays.
            let committed = a.battle_reaction_entry.unwrap_or(a.battle.current_anim);
            let b = &mut a.battle;
            let words = TintWords {
                color: b.render_color,
                blend: b.render_blend,
                selector: b.impact_state,
            };
            // The arm-2 gate compares the committed anim against the cached
            // knockdown entry `+0x1F1`; the engine plays a knockdown through
            // the reaction channel without re-pointing `current_anim`, so
            // the reaction channel's committed entry stands in for that
            // equality.
            // A knockdown committed on the action channel - a seat seeded
            // dead from retail RAM, whose `+0x1D9` already reads the
            // knockdown entry - compares against the cached `+0x1F1` itself,
            // as retail's gate does; with the gate fed `0xFF` there such a
            // body never faded and every row poll over it held for good.
            // Any other reaction entry is what `+0x1D9` reads, so it holds
            // the lanes: the get-up a staged Seru restages on a fallen
            // monster (`0x8004B688..0x8004B6A0`) keeps the body lit while it
            // rises for the absorb, and the fade runs once the get-up ends
            // on idle (`captures/w53-E/films/rikuroa_absorb_long`; the port
            // had read the action channel's `0` and faded the body under the
            // get-up).
            let fade = FadeInputs {
                party,
                committed_anim: committed,
                knockdown_entry: if on_knockdown {
                    committed
                } else {
                    cached_knockdown.unwrap_or(0xFF)
                },
                captured: b.capture_state != 0
                    || (creature_fades
                        && creature_seat == Some(i)
                        && b.render_flag
                            == legaia_engine_battle_vm::battle_formulas::STATE_DEFEAT_FADE),
            };
            let (next, fx) = tint_sm_step(b.render_flag, words, fade, dt);
            b.render_color = next.color;
            b.render_blend = next.blend;
            b.impact_state = next.selector;
            if fx.mode_semi_transparent {
                // Arm 2 ORs `0x81000000` into the mode word `+0x08`
                // (`0x80050230..0x80050244`): the fading body draws additive.
                b.flag_word |= 0x8100_0000;
            }
            if fx.party_fade_done {
                // `0x80050344..0x80050354`: state 0, staged anim 0, the
                // `+0x1DC` fade-done bit, blend `0x800` (already in `next`).
                b.render_flag = 0;
                b.queued_anim = 0;
                b.flag_bits = legaia_engine_battle_vm::battle_action::ActorFlags(
                    legaia_engine_battle_vm::battle_action::ActorFlags::WINDUP_DONE,
                );
                if let Some(s) = stood.get_mut(i) {
                    *s = true;
                }
            }
        }
        // The staged `0` cuts a revived member's kneel, which plays on the
        // reaction channel here.
        for slot in (0..stood.len()).filter(|&s| stood[s]) {
            self.stand_revived_party_member(slot);
        }
    }

    /// The clip-tag arms of `FUN_8004CE2C` (`0x8004D01C..0x8004D32C`): the
    /// acting actor's committed record key and node cursor `+0x68` select
    /// the writes onto it and its target.
    ///
    /// The pass reads the cursor the frame's node advance left, which is the
    /// pose the frame then draws: a Thunder Punch recording
    /// (`battle_garmel_party_gala_thunder_punch_open`, `--fx-spawns
    /// --ghost-trace`) shows Gala's tag-`0x17` clip at cursor `0x40` from
    /// the end of one frame's work, and the target's selector-`2` puffs
    /// (`FUN_801DFDF0` from `0x8004A838`, the target's facing) in the very
    /// next draw. Read ahead of the advance, the port's target took the
    /// tint a pass late, its first two puffs and their `rand()` words a
    /// pass after retail's, and the stream parted there for the rest of the
    /// return.
    // PORT: FUN_8004CE2C (`0x8004D01C..0x8004D32C`, the clip-tag arms)
    pub(in crate::world) fn tick_battle_clip_arms(&mut self) {
        use legaia_engine_battle_vm::battle_impact_fx as ifx;
        self.battle.clip_ribbon = None;
        if self.mode != SceneMode::Battle {
            return;
        }
        let acting = self.battle_ctx.active_actor as usize;
        let Some(actor) = self.actors.get(acting) else {
            return;
        };
        let Some(player) = &actor.battle_animation else {
            return;
        };
        let key = player.attach_key();
        let cursor = player.cursor_sixteenths();
        let target = actor.battle.active_target as usize;
        if actor.battle_monster_id.is_some() {
            // The monster arm (tag `0x3B`, `0x8004D2DC..0x8004D32C`), on the
            // clip's loop counter `+0x21B` (`lbu v1,0x21b(s0)` at
            // `0x8004D2FC`). The actor field mirrors it on the summon creature
            // alone ([`World::mirrors_loop_counter`]), so a monster's own
            // reads off its player: Vera's blood drain reddens her and turns
            // the bitten member blue while its hold loop runs.
            if let Some((own, tgt)) = ifx::monster_render_arm(key, player.loop_cycles_remaining()) {
                if let Some(t) = self.actors.get_mut(target) {
                    t.battle.render_flag = tgt;
                }
                if let Some(a) = self.actors.get_mut(acting) {
                    a.battle.render_flag = own;
                }
            }
            return;
        }
        let char_id = self.party_roster_slot(acting) as u8 + 1;
        let hit_index = actor.battle.input_cursor;
        if let Some(sel) = ifx::clip_impact_acting_selector(char_id, key)
            && let Some(a) = self.actors.get_mut(acting)
        {
            a.battle.impact_state = sel;
        }
        // Vahn's tag-`0x2B` arm writes the acting actor's `+0x21C`.
        if let Some(flag) = ifx::vahn_render_arm(char_id, key, cursor)
            && let Some(a) = self.actors.get_mut(acting)
        {
            a.battle.render_flag = flag;
        }
        // Noa's tag-`0x29` / `0x2D` status arm.
        let first_monster = self
            .battle_monster_slots()
            .into_iter()
            .find(|&(_, _, slot)| slot == 0)
            .map_or(0, |(_, id, _)| id as u8);
        let scripted = self.battle.scripted_fight;
        if ifx::noa_status_arm(char_id, key, hit_index, scripted, first_monster, || {
            self.next_rand()
        }) && let Some(t) = self.actors.get_mut(target)
        {
            t.battle.field_flags |= ifx::NOA_STATUS_BITS;
        }
        let Some(w) = ifx::clip_impact(char_id, key, cursor) else {
            return;
        };
        // `w.effect_at_target` is tag `0x67`'s per-frame
        // `FUN_801E1D98(&target[+0x3C], 0xC)` (`addiu a0,s1,0x3c` in the
        // delay slot at `0x8004D220`, `li a1,0xc` at `0x8004D224`): the
        // chained streak ribbon anchored on the target's display trio
        // `+0x3C / +0x3E / +0x40`, which the previous pass's draw stored
        // (`World::battle_readout_trio`). Its Y is the display height, not
        // the floor: a `--ribbon-trace` recording of Heaven's Drop hands the
        // routine `y = -249 .. -316` over the Theeder's seat.
        if w.effect_at_target
            && let Some([x, y, z]) = self.battle_readout_trio(target)
        {
            let c = |v: f32| v as i16;
            self.battle.clip_ribbon = Some(super::ClipRibbon {
                seat: [c(x), c(y), c(z)],
                trail_id: ifx::GALA_EFFECT_ARG,
            });
        }
        let tint = self
            .tables
            .move_power
            .as_ref()
            .and_then(|t| t.impact_table())
            .map(|t| t[usize::from(w.impact_selector - 1)]);
        let Some(t) = self.actors.get_mut(target) else {
            return;
        };
        if w.freeze_target {
            t.battle.anim_rate = legaia_engine_battle_vm::battle_anim_rate::AnimRate(
                legaia_engine_battle_vm::battle_anim_rate::RATE_FROZEN,
            );
        }
        if let Some(word) = tint {
            t.battle.render_color = word;
        }
        // The selector + full blend arm even without disc data (the freeze
        // is data-free; the tint word just has nothing to carry). Every tint
        // arm stamps `+0x0C = 0x1000` (`sw v0,0xc(s1)` at `0x8004D180` /
        // `0x8004D1DC` / `0x8004D234` / `0x8004D294`).
        t.battle.impact_state = w.impact_selector;
        t.battle.render_blend = legaia_engine_battle_vm::battle_formulas::TINT_BLEND_FULL;
    }

    /// The acting actor's impact-effect class for a landing hit - the
    /// `+0x7A` byte of its committed action record, read off the playing
    /// clip; `0` when nothing is playing (a synthetic battle) or the clip
    /// carries no class.
    pub(in crate::world) fn attacker_impact_class(&self, attacker: usize) -> u8 {
        self.actors
            .get(attacker)
            .and_then(|a| a.battle_animation.as_ref())
            .map(|p| p.impact_class())
            .unwrap_or(0)
    }

    /// The `+0x1DA` a playing knockdown (tag `4`) holds behind it. Retail's
    /// commit writes it when the knockdown installs (`0x8004BED0` with `ra`
    /// on the natural-end path, the get-up `+0x1F2` or a dead member's `7`),
    /// and the decoder's last-frame tween reads it; the engine evaluates the
    /// row at the clip's natural end on the landed HP
    /// (`World::finish_battle_reaction`), so until then this reads the row the
    /// natural end will. A `--watch` on Vahn's `+0x1DA` through Blazing
    /// Slash holds `5` from the knockdown's commit, and the knockdown's last
    /// frames tween toward the get-up's lying first keyframe, where the
    /// engine's tweened toward the idle stance.
    // REF: FUN_8004AD80 (`0x8004BE30..0x8004BF4C`, the tag-4 row)
    fn knockdown_staged_next(&self, slot: usize) -> Option<u8> {
        use legaia_engine_battle_loop::clip_ladder::{LadderInputs, commit_tag_ladder};
        let a = self.actors.get(slot)?;
        if a.battle_reaction != Some(4) {
            return None;
        }
        let map = self.battle_reaction_map(slot)?;
        commit_tag_ladder(LadderInputs {
            tag: 4,
            hp_zero: a.battle.hp == 0,
            party: a.battle_monster_id.is_none(),
            first_monster: self.battle_first_monster_byte(),
            getup_entry: map[3],
        })
        .next
    }

    /// Commit every actor's staged battle anim id (`queued_anim` vs
    /// `current_anim`) through the retail anim-commit ladder. Engine port of
    /// the per-frame consumer that converges `+0x1D9` toward `+0x1DA`:
    ///
    /// - staged `0` converges and resumes the idle loop;
    /// - staged `q < 0x10` plays action-table entry `q` directly (the
    ///   equipment-spliced weapon swings live at `0xC..0xF`); `1` (the
    ///   walk/approach) loops, everything else plays one-shot;
    /// - staged `q >= 0x10` on an actor carrying an art bank materializes
    ///   bank record `q - 0x10` into dynamic slot `0x10`/`0x11` (ids `0x10`
    ///   and `0x1A` install at `0x11`) and **rewrites the staged id to the
    ///   slot number** - `legaia_engine_vm::anim_vm::resolve_staged_anim`;
    ///   without a bank (monsters) the id is a plain entry index;
    /// - an actor with no usable clip converges immediately and clears
    ///   `ADVANCE_DONE` (a zero-length swing), so clip-less hosts keep the
    ///   pre-animation pacing.
    ///
    /// Idempotent per frame (a converged pair is a no-op). Called by
    /// [`Self::step_battle`] (pre-step) and [`Self::tick_battle_animations`].
    // PORT: FUN_8004AD80 (staged-anim commit; the id -> slot/record ladder
    // lives in `legaia_engine_vm::anim_vm::resolve_staged_anim`).
    /// The clip the decoder tweens `slot`'s last frame into - the port of
    /// the next-entry rule's queued arm (`FUN_8004998C`
    /// `0x80049A7C..0x80049BD0`). Retail reads `+0x1DA`; the engine keeps
    /// that byte on two channels, so this resolves the entry the engine will
    /// actually install at the natural end: the reaction channel's staged
    /// entry (idle when `+0x1DC` bit 2 is up or nothing is staged), a byte
    /// staged behind a playing swing, the swing itself on a re-commit, and
    /// otherwise the idle a finished one-shot falls back to. A looping clip
    /// with nothing queued behind it re-queues itself.
    ///
    /// The gate is retail's: HP `+0x14C` non-zero and the queued id below
    /// `0x10`, else the last frame blends toward itself with no Z term. A
    /// monster whose queued stream has a different part count also blends
    /// toward itself, but keeps the Z term (`0x80049B9C` branches into the
    /// `+0xE` arm with `a1 = t0`). The Z term is the **committed** entry's
    /// `+0x0E`; the `+0x228` byte that suppresses it has no store in the
    /// dump corpus and is taken as clear.
    // PORT: FUN_8004998C (`0x80049A7C..0x80049BD0`, the queued-clip arm of
    // the next-entry rule)
    pub(in crate::world) fn battle_tween_target(
        &self,
        slot: usize,
    ) -> Option<legaia_engine_battle::battle_anim::TweenTarget> {
        use legaia_engine_battle::battle_anim::TweenTarget;
        use legaia_engine_battle_vm::battle_action::ActorFlags;
        let a = self.actors.get(slot)?;
        let player = a.battle_animation.as_ref()?;
        let queued: u8 = if let Some((entry, bits)) = a.battle_reaction_stage {
            // A hit staged this one and the seat's next tick commits it: the
            // byte is in `+0x1DA` already, and bit 2 of `+0x1DC` names idle
            // over it (`0x80049AC4..0x80049AF0`, `0x80049B24..0x80049B50`).
            if bits & ActorFlags::EXIT != 0 {
                0
            } else {
                entry
            }
        } else if a.battle_reaction.is_some() {
            // A knockdown whose ladder row stages a next entry also clears
            // `+0x1DC` on the same commit (`sb zero,0x1dc`, the tag-`4` rows),
            // so a bit 2 the engine still holds from before the knockdown is
            // not the one retail's decoder reads: the natural end clears it
            // ahead of its own idle test (`World::finish_battle_reaction`).
            if let Some(next) = self.knockdown_staged_next(slot) {
                next
            } else if a.battle.flag_bits.has(ActorFlags::EXIT) {
                0
            } else {
                // The downed kneel re-commits itself: its `+0x1DA` still reads
                // `8` (`0x8004BF18..0x8004BF24`). A dead body's gate below
                // hides it; one with HP on the kneel, as a revived member's is
                // until its fade ends, leans back into the kneel's own first
                // frame.
                let kneel = legaia_engine_battle_loop::clip_ladder::PARTY_DOWNED_LOOP_ENTRY;
                let restaged = if a.battle_reaction == Some(kneel) {
                    kneel
                } else {
                    0
                };
                a.battle_reaction_next.unwrap_or(restaged)
            }
        } else if let Some(id) = a.battle_staged_anim {
            if player.is_looping() || a.battle.queued_anim != id {
                a.battle.queued_anim
            } else if a.battle.flag_bits.has(ActorFlags::ADVANCE_DONE) {
                id
            } else {
                0
            }
        } else if player.is_looping() && a.battle.queued_anim == 0 {
            a.battle.current_anim
        } else if player.is_looping() {
            // A byte written to the queue under a running loop, its commit
            // still to come: an item user's idle leans into the throw over
            // the idle's last frame (`ropeway_orb_pre_heal`'s clip `10`).
            a.battle.queued_anim
        } else {
            0
        };
        // The creature's seat: its queue byte is whole in `queued_anim`
        // (the module's stores, bumped or bare), and its HP word is its
        // record's ([`Self::battle_hp_word`]).
        let creature = self.casting.summon_actor_slot == Some(slot as u8)
            && self.casting.summon_hp_word.is_some();
        let queued = if creature {
            a.battle.queued_anim
        } else {
            queued
        };
        let hp = if creature {
            self.battle_hp_word(slot)
        } else {
            a.battle.hp
        };
        if hp == 0 || queued >= 0x10 {
            return Some(TweenTarget {
                frame0: None,
                z_bias: 0,
                kept_z: false,
            });
        }
        let z_bias = player.end_root_step();
        let frame0 = if player.is_looping() && queued == a.battle.current_anim {
            Some(player.first_frame().to_vec())
        } else {
            a.battle_action_clips
                .as_ref()
                .and_then(|cl| cl.get(usize::from(queued)))
                .and_then(|c| c.as_ref())
                .and_then(|c| {
                    let own = usize::from(player.variant_track().stream_parts);
                    queued_first_frame(c, own)
                })
        };
        // Retail's monster arm checks the queued stream's part count on the
        // non-idle path only; the player also refuses a frame of another
        // object count for either seat, which a party table never produces.
        let frame0 = frame0.filter(|f| f.len() == player.part_count());
        Some(TweenTarget {
            frame0,
            z_bias,
            kept_z: true,
        })
    }

    /// The pose an after-image ghost of `slot` draws from ring entry `f`.
    ///
    /// The walk `FUN_80049348` puts the ring's record and cursor back on the
    /// node and decodes them again (`jal 0x80048A08` at `0x8004950C`, its
    /// `FUN_8004998C`), so a cursor past its clip's last keyframe blends toward
    /// the clip the actor has queued **now** (`lbu 0x1da` at `0x80049A98`), not
    /// the one it had when the pass ran: a pass behind an art's commit, the
    /// swing's last ghost holds its key where the pass before it had leaned
    /// into the art.
    // PORT: FUN_80049348 (the re-decode against the live queue)
    pub fn battle_ghost_pose(
        &self,
        slot: usize,
        f: &crate::world::BattleGhostFrame,
    ) -> legaia_anm::PoseFrame {
        let mut pose = f.pose.clone();
        // Past the loop window the blend reads the record's window and the live
        // loop counter `+0x21B` (`0x80049A30`, `0x80049A44`) the same way. A bone past the clip's parts keeps the
        // pose the body held.
        let player = self
            .actors
            .get(slot)
            .and_then(|a| a.battle_animation.as_ref());
        if let Some(live) = f.ring_cursor.and_then(|w| player?.window_end_pose(w)) {
            for (out, bone) in pose.bone_outputs.iter_mut().zip(live.bone_outputs) {
                *out = bone;
            }
        }
        if let Some(key) = &f.last_key
            && let Some(target) = self.battle_tween_target(slot)
        {
            for (out, bone) in pose.bone_outputs.iter_mut().zip(key.blend(&target)) {
                *out = bone;
            }
        }
        pose
    }

    /// Seat `slot`'s HP word `+0x14C` as the anim tick and the pose decoder
    /// test it for zero. The summon creature's is its record's `+0x0C`: the
    /// seat installer runs the monster seat loader on seat 7
    /// (`jal 0x80054CB0` with `a1 = 4` at `0x801F1D1C`, the stores at
    /// `0x8005516C..0x8005517C`), so the word stands non-zero from the seat
    /// on (`0x180` on Zenoir's, `0x240` on Freed's). The engine keeps no HP
    /// on the creature's actor, which no damage site may find.
    // REF: FUN_80054CB0 (`0x80055148..0x8005517C`, the HP word from record `+0x0C`)
    pub(in crate::world) fn battle_hp_word(&self, slot: usize) -> u16 {
        if self.casting.summon_actor_slot == Some(slot as u8)
            && let Some(hp) = self.casting.summon_hp_word
        {
            return hp;
        }
        self.actors.get(slot).map_or(0, |a| a.battle.hp)
    }

    /// The floor part `FUN_801DEA50`'s direct arm seats for codes
    /// `0x81..=0x83` (`0x801DEEC0..0x801DEF08`): the actor's body pair
    /// `+0x3C..+0x43` copied to the stack with the height zeroed
    /// (`sh zero,0x12(sp)`), and `FUN_80050ED4` on
    /// [`legaia_engine_effects::action_effect_script::FLOOR_PART_RECORD`] at
    /// scale `node[+0x58] << 1` (`sll a3,a3,0x11` / `sra a3,a3,0x10`). The
    /// angle trio at `sp+0x18` is whatever the walk's stack held (the table
    /// arm's stores); the part is a flat ring, seated unturned here. The
    /// controller rumble stores that follow (`0x801DEF24..0x801DEF54`, under
    /// `0x800845C8 == 0`) jolt both motors to `0x80`, fading at `0xC` a
    /// frame step.
    ///
    /// PORT: FUN_801DEA50 (`0x801DEEC0..0x801DEF54`, the floor part and its rumble)
    pub(super) fn seat_effect_floor_part(&mut self, i: usize) {
        let Some(a) = self.actors.get(i) else {
            return;
        };
        let (x, z) = a
            .battle
            .seat
            .unwrap_or((a.move_state.world_x, a.move_state.world_z));
        let radius = self.battle_node_radius(i);
        self.spawn_battle_record_posed(
            legaia_engine_effects::action_effect_script::FLOOR_PART_RECORD,
            [x, 0, z],
            [0; 3],
            (radius << 1) as u16,
        );
        self.battle_rumble(legaia_engine_system::rumble::battle_writes::FLOOR_PART);
    }

    /// `*(actor[+0x22C]) + 0x58`, the render node's size: the record size
    /// class `<< 5` on a monster seat ([`legaia_engine_battle::monster_catalog`]),
    /// the creature record's on the summon seat
    /// ([`legaia_engine_battle_loop::cast_fx_state::CastFxState::summon_body_radius`]), and
    /// [`PARTY_BODY_RADIUS`] otherwise.
    pub(in crate::world) fn battle_node_radius(&self, i: usize) -> i16 {
        if self.casting.summon_actor_slot == Some(i as u8)
            && let Some(r) = self.casting.summon_body_radius
        {
            return r;
        }
        if let Some(r) = self.actors.get(i).and_then(|a| a.battle.render_radius) {
            return r;
        }
        match self.actors.get(i).and_then(|a| a.battle_monster_id) {
            Some(id) => self
                .tables
                .monster_catalog
                .get(id)
                .map_or(0, |d| i16::from(d.size_class) << 5),
            None if i < usize::from(self.party.party_count) => self.battle_separation_radius(i),
            None => PARTY_BODY_RADIUS,
        }
    }
}

#[cfg(feature = "test-drivers")]
impl World {
    /// Step actor `i`'s committed effect script at clip frame `frame`, as the
    /// battle frame's per-actor pass does (`FUN_801DEA50`,
    /// [`Self::step_actor_effect_script`]).
    pub fn drive_step_actor_effect_script(&mut self, i: usize, frame: i16) {
        self.step_actor_effect_script(i, frame);
    }
}

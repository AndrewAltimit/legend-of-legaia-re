//! The staged-anim commit's **clip-tag ladder** and the reaction chain it
//! drives.
//!
//! Every path through the commit `FUN_8004AD80` converges at `0x8004BDD8`:
//! the new entry is installed at node `+0x4C` and `+0x1D9 = +0x1DA`, then the
//! routine tests the **new** entry's tag byte `+0x00` once
//! (`0x8004BE30..0x8004BF4C`, `see ghidra/scripts/funcs/8004ad80.txt`):
//!
//! | tag | condition | writes |
//! |---|---|---|
//! | `2` | first monster `0xB3` / `0xB5`, committing actor at HP `0` | the entry's tag becomes `4` in place (then the tag-`4` row runs); for `0xB3` also entry `+0x56 += 1` |
//! | `4` | HP not `0` | `+0x1DA = +0x1F2` (the get-up), `+0x1DC = 0` |
//! | `4` | HP `0`, party seat | `+0x1DA = 7`, `+0x1DC = 0` |
//! | `5` | - | `+0x1DC \|= 4` |
//! | `7` | - | `+0x1DA = 8` |
//! | `8` | - | `+0x1DC \|= 8` |
//!
//! `+0x1DA` is the next entry staged behind the playing one: the anim tick's
//! natural-end path (`FUN_80047430` `0x80047B30..0x80047B58`) replaces it with
//! `0` when `+0x1DC` bit `0x4` is set, masks `+0x1DC &= 0xF8` (bit `0x8`
//! survives) and calls the commit again. So a downed party member's chain is
//! knockdown, entry `7`, entry `8`, and entry `8` then re-commits itself at
//! every natural end with the root-motion latch (`+0x1DC` bit `0x8`,
//! `0x80047D20`) raised. Three catalogued battle states read a dead party
//! member at current = queued = `8`, `+0x1DC = 8`.
//!
//! The monster-death arm earlier in the commit (`0x8004B094..0x8004B6A0`)
//! fires when the **previous** entry carried tag `4`, the committing actor is
//! a monster seat and its HP is `0`: it re-installs that entry held on its
//! last frame, runs the death spoils (`battle_steal`), sets `+0x21C = 2` and
//! `+0x1DC |= 8`, and - with a Seru staged in `ctx[+0x269]` - overwrites
//! `+0x1DC = 4` and stages the get-up `+0x1F2` (`0x8004B688..0x8004B6A0`), so
//! the fallen monster rises for the absorb. Captures read both arms: a dead
//! monster held on its knockdown entry with `+0x1DC = 8`, and one on its
//! get-up entry with `+0x1DC = 4` while `ctx[+0x269] = 1`.
//!
//! ## One channel, one timing seam
//!
//! The engine plays hit reactions on its own channel
//! ([`crate::world::Actor::battle_reaction`] - the tag of the reaction-family
//! clip playing - plus [`crate::world::Actor::battle_reaction_next`], the
//! mirror of `+0x1DA` behind it) and keeps `+0x1DC` in
//! `battle.flag_bits`. The ladder runs at the reaction's commit
//! ([`World::commit_battle_reaction_entry`]) for every row except the tag-`4`
//! HP test: the port stages the reaction inside the hit, ahead of the combo
//! total's HP write (`World::apply_combo_total`), where retail's commit runs
//! on the next anim tick with that write already landed. So the knockdown's
//! row is evaluated at the clip's natural end on the live HP - the same value
//! retail's commit saw, as long as nothing revives the actor mid-fall.

use super::*;
use legaia_engine_battle_loop::clip_ladder::*;

use legaia_engine_battle_vm::battle_action::ActorFlags;

impl World {
    /// The battle's first monster id as the one byte retail's
    /// `0x8007BD0C` holds (`0` when there is none).
    pub(in crate::world) fn battle_first_monster_byte(&self) -> u8 {
        self.battle_formation_cell(0)
    }

    /// The Jette count over the monster seats as they stand
    /// ([`legaia_engine_battle_vm::battle_impact_fx::jette_count_clears`]).
    pub(in crate::world) fn apply_jette_count(&mut self) {
        let first = usize::from(self.party.party_count);
        let standing = self
            .actors
            .iter()
            .skip(first)
            .filter(|a| a.battle_monster_id.is_some() && a.battle.liveness != 0)
            .count();
        if legaia_engine_battle_vm::battle_impact_fx::jette_count_clears(
            self.battle_first_monster_byte(),
            standing,
        ) {
            self.battle.formation_second_cleared = true;
        }
    }

    /// The formation's monster-id cell `n` (`0x8007BD0C + n`): the id of the
    /// monster seated `n` places past the party, `0` for an empty seat.
    pub(in crate::world) fn battle_formation_cell(&self, n: u8) -> u8 {
        if n == 1 && self.battle.formation_second_cleared {
            return 0;
        }
        self.battle_monster_slots()
            .into_iter()
            .find(|&(_, _, slot)| slot == n)
            .map_or(0, |(_, id, _)| id as u8)
    }

    /// Actor `slot`'s current anim `+0x1D9`: the reaction channel's entry
    /// while a reaction plays, else the action channel's id.
    pub fn battle_current_anim(&self, slot: usize) -> u8 {
        self.actors.get(slot).map_or(0, |a| {
            a.battle_reaction_entry.unwrap_or(a.battle.current_anim)
        })
    }

    /// Whether actor `slot` is on its knockdown `+0x1F1`, or on its get-up
    /// `+0x1F2` when that is non-zero - the test the post-strike arms
    /// `0x1F` / `0x20` fork the camera to case `8` on
    /// (`0x801E3A88..0x801E3AC4` / `0x801E5660..0x801E5684`).
    pub fn battle_on_knockdown(&self, slot: usize) -> bool {
        let Some(map) = self.battle_reaction_map(slot) else {
            return false;
        };
        let cur = self.battle_current_anim(slot);
        cur == map[2] || (cur == map[3] && cur != 0)
    }

    /// The post-strike arms' two clip tests on `acting`'s target
    /// `actor[+0x1DD]`: on its knockdown / get-up ([`Self::battle_on_knockdown`]),
    /// and on the death clip `7` / `8`. `(false, false)` with no target.
    pub fn battle_target_clip_tests_of(&self, acting: u8) -> (bool, bool) {
        let Some(t) = self
            .actors
            .get(usize::from(acting))
            .map(|a| usize::from(a.battle.active_target))
            .filter(|&t| t < 8)
        else {
            return (false, false);
        };
        (
            self.battle_on_knockdown(t),
            matches!(self.battle_current_anim(t), 7 | 8),
        )
    }

    /// [`Self::battle_target_clip_tests_of`] on the acting seat, tagged with
    /// it, as the SM's pass leaves them (`BattleState::sm_ran_target_clip`).
    pub(in crate::world) fn battle_target_clip_tests(&self) -> (u8, bool, bool) {
        let acting = self.battle_ctx.active_actor;
        let (knocked, death) = self.battle_target_clip_tests_of(acting);
        (acting, knocked, death)
    }

    /// Whether seat `slot`'s reaction map stands blank: the first monster
    /// seat while Cort's Mystic Shield is up. PROT 0940's arm 4 zeroes the
    /// five bytes `+0x1EF..+0x1F3` beside the shield word
    /// (`0x801F7678..0x801F76C0`), and the break restores them with the word
    /// cleared (`FUN_8004CE2C`, `0x8004D5E0..0x8004D658`), so the word tells
    /// the two apart. Under it a melee hit stages nothing and a module's hit
    /// stages clip `0`, the idle over again.
    pub(in crate::world) fn battle_reactions_blanked(&self, slot: usize) -> bool {
        slot == usize::from(self.party.party_count) && self.battle.mystic_shield_up()
    }

    /// Actor `slot`'s `+0x1EF..+0x1F3` reaction map; `None` without clips.
    pub(in crate::world) fn battle_reaction_map(&self, slot: usize) -> Option<[u8; 5]> {
        let actor = self.actors.get(slot)?;
        let clips = actor.battle_action_clips.as_ref()?;
        if actor.battle_monster_id.is_none() {
            return Some(PARTY_REACTION_MAP);
        }
        if self.battle_reactions_blanked(slot) {
            return Some([0; 5]);
        }
        let tags: Vec<u8> = clips
            .iter()
            .map(|c| {
                c.as_ref().map_or(
                    legaia_actor_formats::monster_archive::NO_ACTION_ENTRY,
                    |c| c.action_id,
                )
            })
            .collect();
        Some(monster_reaction_map(&tags))
    }

    /// The commit's sustained-cue teardown (`lbu v1,0x1db(s1)` /
    /// `lbu v0,0x1da(s1)` / `beq` / `jal 0x80017910` at
    /// `0x8004AE54..0x8004AE68`): a commit whose staged id differs from the
    /// one the seat latched keys off the held sustained SFX run, whichever
    /// actor keyed it, and the latch then takes the staged id
    /// (`0x8004AEB0..0x8004AEB8`). Retail has one clip channel, so a hit
    /// reaction's install and its hand-off back to idle are commits like any
    /// other: a victim's flinch cuts a looping attack sound, and the end of
    /// the reaction that keyed a sustained cue releases it, so the next seat's
    /// push of that cue is no longer a held repeat
    /// ([the repeat rule](../../../../../docs/formats/sfx-table.md#a-held-sustained-cue-drops-its-repeat)).
    /// The engine plays reactions on a channel of its own, so the latch is
    /// kept apart from [`legaia_engine_battle_vm::battle_action::BattleActor::latched_anim`],
    /// which only the action channel's commit writes.
    // REF: FUN_8004AD80, FUN_80017910
    pub(in crate::world) fn commit_sustained_teardown(&mut self, slot: usize, staged: u8) {
        let Some(a) = self.actors.get_mut(slot) else {
            return;
        };
        let differs = a.battle_commit_latch != staged;
        a.battle_commit_latch = staged;
        if differs {
            self.audio
                .sfx_ring_ops
                .push(legaia_engine_system::sound_state::SfxRingOp::ReleaseSustained);
        }
    }

    /// Commit action entry `entry` onto actor `slot`'s reaction channel: the
    /// engine's half of the commit `FUN_8004AD80` for an entry the damage
    /// primitive or the ladder staged. Runs the ladder on the entry's tag
    /// (the tag-`4` HP row excepted - see the module docs). Returns `false`
    /// when the entry holds no playable clip.
    pub(in crate::world) fn commit_battle_reaction_entry(
        &mut self,
        slot: usize,
        entry: u8,
    ) -> bool {
        let Some(clip) = self
            .actors
            .get(slot)
            .and_then(|a| a.battle_action_clips.as_ref())
            .and_then(|c| c.get(usize::from(entry)))
            .and_then(|c| c.clone())
        else {
            return false;
        };
        self.commit_sustained_teardown(slot, entry);
        let Some(player) =
            legaia_engine_battle::battle_anim::MonsterAnimPlayer::new_one_shot(&clip)
        else {
            return false;
        };
        let first_monster = self.battle_first_monster_byte();
        // The cue-cursor seed reads the clip still playing (`+0x1D9`) and its
        // juggle byte `+0x1F7` as the last tick left them, before the
        // install below replaces either.
        let cue_cursor = self.battle_reaction_map(slot).map_or(0, |map| {
            let a = &self.actors[slot];
            let first_cue = clip
                .effect_script
                .get(0x56..0x58)
                .map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
            recommit_cue_cursor(
                map,
                self.battle_current_anim(slot),
                entry,
                a.battle_juggle_window,
                a.battle_monster_id.is_none(),
                first_cue,
            )
        });
        let actor = &mut self.actors[slot];
        let inputs = LadderInputs {
            tag: clip.action_id,
            hp_zero: actor.battle.hp == 0,
            party: actor.battle_monster_id.is_none(),
            first_monster,
            getup_entry: 0,
        };
        let w = commit_tag_ladder(inputs);
        // The commit's unconditional rate decay runs for a reaction install
        // too (`0x8004B080..0x8004B090`, ahead of the staged-id arms): a
        // body slowed or frozen when its reaction commits plays it at half
        // speed. PROT 0912's damage arm stages the knockdown and drops the
        // victim to `2` in one pass; the commit lifts it to `4`, which
        // retail's RAM holds through the knockdown.
        actor.battle.anim_rate =
            legaia_engine_battle_vm::battle_anim_rate::commit_rate_decay(actor.battle.anim_rate);
        actor.battle_animation = Some(player);
        actor.battle_reaction = Some(w.tag);
        actor.battle_reaction_entry = Some(entry);
        actor.battle_reaction_next = None;
        actor.battle_pose = None;
        // Tag 4's staging waits for the natural end (module docs); every
        // other row lands now.
        if w.tag != 4 {
            actor.battle_reaction_next = w.next;
            match w.flags {
                AnimFlagWrite::Keep => {}
                AnimFlagWrite::Clear => actor.battle.flag_bits = ActorFlags::empty(),
                AnimFlagWrite::Or(bits) => actor.battle.flag_bits.set(bits),
            }
        }
        // Record committed: swap in its effect script + zero the cursor
        // (retail `sb zero,0x1f5` on every commit).
        actor.battle_effect_script = Some(clip.effect_script).filter(|s| !s.is_empty());
        actor.battle_effect_cursor = 0;
        actor.battle_anim_cue_cursor = cue_cursor;
        actor.battle_clip_commits = actor.battle_clip_commits.wrapping_add(1);
        true
    }

    /// Whether a staged reaction waits for the struck seat's own node tick
    /// ([`Self::stage_battle_reaction_entry`]): in battle, on retail's
    /// cadence, where the anim pass runs each seat's tick after the action
    /// SM. Per vsync the anim walk runs ahead of the SM, and the reaction
    /// installs at the hit as it always has.
    pub(in crate::world) fn battle_reaction_waits_for_node_tick(&self) -> bool {
        self.mode == legaia_engine_mode::mode::SceneMode::Battle
            && self.toggles.battle_sm_frame_cadence
    }

    /// Stage reaction entry `entry` on actor `slot` the way the damage
    /// primitive and the melee kernel do: `+0x1DA = entry` with `bits` ORed
    /// into `+0x1DC` (`FUN_800402F4` `0x80042118..0x80042170`: `1`, and `4`
    /// on the flinch arm; `FUN_801EC3E4`: `5`). Neither calls the commit; the
    /// seat's own next node tick does, after its advance
    /// ([`Self::commit_staged_battle_reaction`]). A later stage overwrites an
    /// earlier one, as the store does. Returns `false` when the entry holds
    /// no playable clip (nothing is staged).
    ///
    /// Off retail's cadence the commit runs here
    /// ([`Self::battle_reaction_waits_for_node_tick`]).
    // PORT: FUN_800402F4 (`0x80042118..0x80042170`, the reaction stage)
    pub(in crate::world) fn stage_battle_reaction_entry(
        &mut self,
        slot: usize,
        entry: u8,
        bits: u8,
    ) -> bool {
        if !self.battle_reaction_waits_for_node_tick() {
            return self.commit_battle_reaction_entry(slot, entry);
        }
        let playable = self
            .actors
            .get(slot)
            .and_then(|a| a.battle_action_clips.as_ref())
            .and_then(|c| c.get(usize::from(entry)))
            .and_then(|c| c.as_ref())
            .is_some_and(|c| {
                legaia_engine_battle::battle_anim::MonsterAnimPlayer::new_one_shot(c).is_some()
            });
        if !playable {
            return false;
        }
        self.actors[slot].battle_reaction_stage = Some((entry, bits));
        true
    }

    /// A reaction staged on seat `i` under `+0x1DC` bit 0 over an entry whose
    /// `+0x76` lock is clear: its tick commits it at the cut, ahead of the
    /// natural-end test.
    // PORT: FUN_80047430 (`0x800478F4..0x80047948`, the bit-0 branch and the lock)
    pub(in crate::world) fn reaction_cuts_ahead_of_end(&self, i: usize) -> bool {
        self.actors.get(i).is_some_and(|a| {
            a.battle_reaction_stage
                .is_some_and(|(_, bits)| bits & 1 != 0)
                && a.battle_animation
                    .as_ref()
                    .is_some_and(|p| p.hit_source().is_none_or(|s| s.event_lock == 0))
        })
    }

    /// Seat `i`'s own node tick deciding what becomes of the reaction staged
    /// on it, after the tick's advance and the old clip's hit / effect / cue
    /// walks (`FUN_80047430` `0x800478EC..0x80047B58`, through
    /// [`legaia_engine_battle_vm::battle_action::tick_commits`]):
    ///
    /// * bit 0 cuts the playing clip now unless its entry carries the
    ///   `+0x76` lock, and the cut first carries the body along its facing by
    ///   the outgoing entry's `+0x0E`, pro-rated by the advanced cursor frame
    ///   (`0x80047950..0x80047A28`);
    /// * a locked clip plays on, and its natural end commits the staged
    ///   entry - or idle, when bit 2 is up, which drops the reaction;
    /// * otherwise the stage waits for the next tick.
    ///
    /// `natural_end` says the playing clip crossed its end on this tick's
    /// advance (a looping clip's wrap included). `prev_juggle` is the
    /// `+0x1F7` byte the last tick left, which the commit's cue-cursor seed
    /// reads; the byte is then rewritten on the clip the commit installed,
    /// as the tick writes it after its commits (`0x80047E28..0x80047E54`).
    /// Returns whether a reaction was committed.
    ///
    /// PORT: FUN_80047430 (`0x800478EC..0x80047B58`, the commit sites, for a
    /// staged reaction)
    pub(in crate::world) fn commit_staged_battle_reaction(
        &mut self,
        i: usize,
        natural_end: bool,
        prev_juggle: bool,
    ) -> bool {
        let Some((entry, bits)) = self.actors.get(i).and_then(|a| a.battle_reaction_stage) else {
            return false;
        };
        let new_frames = self
            .actors
            .get(i)
            .and_then(|a| a.battle_action_clips.as_ref())
            .and_then(|c| c.get(usize::from(entry)))
            .and_then(|c| c.as_ref())
            .map_or(0, |c| c.frame_count.min(255) as u8);
        // What the playing clip gives the commit sites: its event list and
        // lock, its advanced cursor frame and frame count, and the cut's
        // `+0x0E` step. A one-shot the engine holds past its natural end is
        // one retail had already replaced at that end (`FUN_8004AD80` from
        // `0x80047B54`), and the clip it committed is what this cut would
        // read: an unlocked entry with nothing left to carry.
        let cuts_ahead = self.reaction_cuts_ahead_of_end(i);
        let playing = self.actors[i].battle_animation.as_ref().map(|p| {
            let (frames, lock) = p
                .hit_source()
                .map_or(([0; 4], 0), |s| (s.event_frames, s.event_lock));
            let count = p.frame_count().min(255) as u8;
            let frame = p.current_frame();
            let held = p.finished() && !natural_end;
            // The natural-end test reads the cursor against the frame
            // count, where the player holds a finished one-shot on its last
            // keyframe and wraps a looping clip: this tick's crossing is the
            // natural end either way.
            let tested = if natural_end { i16::from(count) } else { frame };
            // The bit-0 cut stands ahead of the natural-end test
            // (`0x800478F4` to `0x80047940`, the test at `0x80047A48`), so on
            // the pass that crosses the end it takes its share off the cursor
            // the advance left, past the frame count
            // (`lhu v0,0x68(s5)` at `0x80047990`), and the end's own carry is
            // never made ([`Self::reaction_cuts_ahead_of_end`]). Any other
            // crossing has already carried the body the whole `+0x0E`
            // (the natural-end step of `World::tick_battle_animations_walk`).
            let (frame, step) = match (natural_end, cuts_ahead) {
                (true, true) => (p.walked_frame(), p.end_root_step()),
                (true, false) => (frame, 0),
                (false, _) => (frame, p.end_root_step()),
            };
            if held {
                ([0; 4], 0, 0, 0, count, 0)
            } else {
                (frames, lock, frame, tested, count, step)
            }
        });
        let Some((frames, lock, frame, tested, count, step)) = playing else {
            self.actors[i].battle_reaction_stage = None;
            return self.commit_staged_reaction_now(i, entry, prev_juggle);
        };
        let out = legaia_engine_battle_vm::battle_action::tick_commits(
            bits,
            entry,
            &frames,
            None,
            lock,
            tested,
            count,
            (0, new_frames),
        );
        if out.cut.is_some() {
            self.actors[i].battle_reaction_stage = None;
            // The cut's displacement, along the heading the stage turned the
            // body onto (`0x80047950..0x80047A28`; `+0x228` taken as clear).
            if step != 0 {
                let a = &mut self.actors[i];
                let (sin, cos) = legaia_engine_system::trig::trig12(a.battle.facing_angle);
                let (dx, dz) = legaia_engine_battle_vm::battle_action::motion::event_cut_root_step(
                    sin, cos, step, frame, count,
                );
                a.move_state.world_x = a.move_state.world_x.wrapping_add(dx as i16);
                a.move_state.world_z = a.move_state.world_z.wrapping_add(dz as i16);
            }
            return self.commit_staged_reaction_now(i, entry, prev_juggle);
        }
        match out.natural_end {
            Some((_, staged)) => {
                self.actors[i].battle_reaction_stage = None;
                staged != 0 && self.commit_staged_reaction_now(i, staged, prev_juggle)
            }
            None => false,
        }
    }

    /// The pose the draw after a node's tick decodes when that tick committed
    /// a clip: the committed entry on its first keyframe, not the pose the
    /// slice's advance decoded off the clip it left. `FUN_8004AD80` zeroes the
    /// node cursor (`sh zero,0x68` at `0x8004B068`) and the draw tick's
    /// decoder `FUN_8004998C` reads the node's entry at that cursor, so the
    /// pass shows keyframe 0 and stores the body pair `+0x3C` / `+0x40` the
    /// next pass's range law and separation read off it. `kor_shade_strike`:
    /// the struck Vahn's body pair on the commit pass reads `(-16, -144)`, the
    /// reaction's keyframe 0. The same holds for an attacker's own strike
    /// clip: `battle_ropeway_party_gala_flying_knee_mid`'s retail film holds
    /// Gala's body pair on clip `0x0F` at cursor `0` at `(-260, -133)`, its
    /// first keyframe, the vsync after the commit. Objects past the new
    /// clip's stream keep the pose the body held.
    // PORT: FUN_80047430 (`0x80047E58..0x80048060`, the history push after the commits)
    // REF: FUN_8004998C (the draw's decode at the zeroed cursor)
    pub(in crate::world) fn show_committed_first_keyframe(&mut self, i: usize) {
        let creature_seat = self.casting.summon_actor_slot == Some(i as u8);
        let creature_channel = self
            .casting
            .creature_channel_object
            .filter(|_| creature_seat);
        // The ring slot this pass's push wrote, if the seat's tick has pushed
        // on this frame yet. A cast module's bump commits ahead of the tick
        // (`World::commit_bumped_clip`), where retail's commit runs inside it
        // ahead of the push (`0x800478EC..0x80047A44`, then `0x80047E58`):
        // the push then stamps the new clip, and the slot in front is still
        // the last pass's, the old clip's. Rewritten, the ring held two of
        // the new clip's entries for retail's one, and Lu Delilas' last
        // ghost of Plasma Strike (depth `4` at rate `8` on the Done band's
        // first frame, `--ghost-trace`) went out a pass early.
        let pushed_now = self.battle.ring_push_frame.get(i).copied()
            == Some(self.battle.frame_clock.frame_of(self.clock.display_frames));
        let a = &mut self.actors[i];
        if let Some(p) = a.battle_animation.as_ref() {
            // The ring's id for this pass is the committed clip's as well:
            // the natural-end commit (`jal 0x8004AD80` at `0x80047B54`, which
            // stores `+0x1D9` at `0x8004BDE0` behind an art install's ring
            // clear) runs ahead of the shift and of the id store
            // (`lbu 0x1d9` / `sb 0x1fb` at `0x80047FCC..0x80047FD4`, a
            // monster's record bytes at `0x80048044..0x80048060`). So the
            // after-image walk's gate opens `step` passes after an art's
            // install and shuts `step` passes after the clip that follows it
            // commits, not a pass later.
            let ring_id = if a.battle_monster_id.is_none() && !creature_seat {
                legaia_engine_battle::battle_afterimage::party_ring_id(a.battle.current_anim)
            } else {
                legaia_engine_battle::battle_afterimage::monster_ring_id(
                    p.attach_key(),
                    p.solo_flag(),
                )
            };
            let ghost_eligible = legaia_engine_battle::battle_afterimage::ghost_eligible(ring_id);
            let mut pose = p.pose_at_sixteenths(0);
            if let Some(prev) = a.pose_frame.as_ref() {
                let n = pose.bone_outputs.len();
                if let Some(rest) = prev.bone_outputs.get(n..) {
                    pose.bone_outputs.extend_from_slice(rest);
                }
            }
            crate::world::actors::battle_anim::place_channel_object(&mut pose, creature_channel);
            let (key, variant) = (p.attach_key(), p.variant_track());
            // The ring's entry and cursor are the committed clip's, so a ghost
            // of this pass wears that clip's morph at cursor `0`: Kemaro's
            // looping bite drew its head's ghost in the wrap's morph.
            let morphs = crate::world::actors::battle_anim::clip_morph_weights(
                p,
                a.battle_clip_morphs.as_deref(),
                0,
            );
            if let Some(front) = a.battle_pose_history.front_mut().filter(|_| pushed_now) {
                front.pose = pose.clone();
                front.last_key = None;
                front.ring_cursor = None;
                front.clip_key = key;
                front.variant_track = variant;
                front.frame = 0;
                front.morphs = morphs;
                front.ghost_eligible = ghost_eligible;
            }
            a.pose_frame = Some(pose);
            // The mesh swap stands behind both commits (`jal 0x8004CCD4` at
            // `0x80048030`, past `0x80047A3C` / `0x80047B54`), so it reads
            // the committed entry at cursor `0`, and the draw takes as many
            // channels as that entry's stream has parts. Left on the old
            // clip's, the pass that ended one of Gala's seventeen-part
            // swings drew the two swing objects parked in his hand.
            crate::world::actors::battle_anim::step_model_table(
                &mut a.battle_model_table,
                &mut a.battle_drawn_objects,
                variant,
                0,
            );
        }
    }

    /// The commit of a staged reaction inside the seat's tick, with the
    /// `+0x1F7` byte as the commit reads it and as the tick rewrites it.
    fn commit_staged_reaction_now(&mut self, i: usize, entry: u8, prev_juggle: bool) -> bool {
        let now = self.actors[i].battle_juggle_window;
        self.actors[i].battle_juggle_window = prev_juggle;
        let committed = self.commit_battle_reaction_entry(i, entry);
        if committed {
            self.show_committed_first_keyframe(i);
        }
        self.actors[i].battle_juggle_window = if committed {
            Self::juggle_window_open(&self.actors[i])
        } else {
            now
        };
        committed
    }

    /// Actor `slot`'s reaction clip reached its natural end: the
    /// `FUN_80047430` natural-end path followed by the next commit's two
    /// reaction-relevant arms (the monster-death arm and the tag ladder's
    /// staged `+0x1DA`). `playing` is the tag of the finished clip.
    pub(in crate::world) fn finish_battle_reaction(&mut self, slot: usize, playing: u8) {
        let party = usize::from(self.party.party_count);
        let first_monster = self.battle_first_monster_byte();
        let seru_staged = self.battle_ctx.absorbed_seru != 0;
        let Some(map) = self.battle_reaction_map(slot) else {
            Self::end_battle_reaction(&mut self.actors[slot]);
            return;
        };
        let a = &mut self.actors[slot];
        let hp_zero = a.battle.hp == 0;
        let is_party = a.battle_monster_id.is_none();
        // The knockdown's own ladder row, evaluated on the landed HP.
        if playing == 4 {
            let w = commit_tag_ladder(LadderInputs {
                tag: 4,
                hp_zero,
                party: is_party,
                first_monster,
                getup_entry: map[3],
            });
            a.battle_reaction_next = w.next;
            if w.flags == AnimFlagWrite::Clear {
                a.battle.flag_bits = ActorFlags::empty();
            }
        }
        // Natural end (`0x80047B30..0x80047B58`).
        let idle = a.battle.flag_bits.has(ANIM_FLAG_IDLE_AT_END);
        let (flags, _) =
            legaia_engine_battle_vm::battle_action::natural_end_commit(a.battle.flag_bits.0, 0);
        a.battle.flag_bits = ActorFlags(flags);
        // The monster-death arm: previous entry tagged 4, monster seat, HP 0.
        // It runs whatever bit 2 staged - it re-installs the entry itself.
        // The death arm is reached through a commit, which tears a held
        // sustained run down when its staged id differs from the latched
        // knockdown (`0x8004AE54..0x8004AE68`). The knockdown's ladder row
        // writes neither `+0x1DA` nor `+0x1DC` for a monster at HP `0`
        // (`0x8004BEB4..0x8004BEE0`), so the natural end stages the
        // knockdown's own id - no teardown - unless `+0x1DC` bit 2 survived
        // into it (the cut commit masks `0xFC` at `0x80047A38`, keeping it),
        // in which case it stages `0` (`0x80047B44`) and the run is released.
        // Later passes of the held knockdown commit the same id again: the
        // latch already holds it.
        if playing == 4 && hp_zero && !is_party && idle {
            self.commit_sustained_teardown(slot, 0);
        }
        let a = &mut self.actors[slot];
        if playing == 4 && hp_zero && !is_party {
            let victim_flags = a.battle.flag_bits.0;
            a.battle.flag_bits.set(ANIM_FLAG_ROOT_LATCH);
            // `sb v1,0x21c(s1)` with `v1 = 2` at `0x8004B66C`: the body enters
            // the defeat fade, whose lanes step to black while the actor holds
            // its knockdown (or idle) frame - after the get-up, when a Seru is
            // staged. The engine's resting colour word is `0` for neutral, so
            // the fade starts from the neutral word it stands for - on
            // **entry** only. The arm re-runs on every pass the finished
            // knockdown holds, and a body the fade has already walked to
            // black reads the same `0`: re-stamping it there restarted the
            // fade, so the body never went and state `0x20`'s reaction hold
            // never let go.
            Self::enter_defeat_fade(a);
            // The defeat cue: static `0x0D` stored straight into ring slot
            // `ctx[+0x09]` (`li v1,0xd` / `sh v1,0x0(v0)` at `0x8004B27C`,
            // cursor `+1` mod 4 at `0x8004B25C..0x8004B298`), once - the arm
            // raises `+0x1DC` bit 3 at its end (`0x8004B670`) and the cue
            // sits behind `+0x1DC & 8 == 0` (`0x8004B200`). It is skipped
            // with a Seru staged (`ctx[+0x269]`, `0x8004B214`) and, for a
            // monster, in a scripted fight (`ctx[+0x287]`, `0x8004B224`)
            // unless the formation's second cell `gp+0x9F5` holds a monster
            // (`legaia_engine_battle::battle_steal::defeat_cue_due`).
            // The gate is the victim's own `+0x1DC` bit 3, not the fade: a
            // cast module can raise the fade first (PROT 0908's finisher
            // stores `+0x21C = 2` on the seat it kills, `0x801F7D90`), and
            // retail's cue still sounds when the death arm then runs.
            // The Jette count (`0x8004B0F4..0x8004B180`) runs ahead of the
            // credit and the cue: Jette and every clone down clears the
            // formation's second cell.
            self.apply_jette_count();
            let second_cell = self.battle_formation_cell(1);
            if legaia_engine_battle::battle_steal::defeat_cue_due(
                victim_flags,
                seru_staged,
                self.battle.no_escape,
                second_cell,
                legaia_engine_battle::battle_steal::PARTY_SEATS,
            ) {
                let c = self.battle.defeat_cue_cursor;
                self.battle.defeat_cue_cursor = if c + 1 >= 4 { 0 } else { c + 1 };
                self.audio.sfx_ring_ops.push(
                    legaia_engine_system::sound_state::SfxRingOp::WriteSlot(c, 0x0D),
                );
            }
            if slot >= party {
                // The Monsters Defeated word of the member holding the action
                // (`0x8004B184..0x8004B1F4`), once per death: the arm's own
                // `+0x1DC` bit 3 gates it, as it does the cue.
                let acting = self.battle_ctx.active_actor;
                let seat = if usize::from(acting) < party {
                    acting
                } else {
                    legaia_engine_battle::battle_steal::PARTY_SEATS
                };
                if let Some(seat) =
                    legaia_engine_battle::battle_steal::defeat_credit(seat, victim_flags)
                {
                    self.credit_monster_defeated(seat);
                }
                self.resolve_monster_death_spoils(slot);
            }
            if seru_staged {
                // `0x8004B688..0x8004B6A0`: the fallen monster rises.
                self.actors[slot].battle.flag_bits = ActorFlags(ANIM_FLAG_IDLE_AT_END);
                if !self.commit_battle_reaction_entry(slot, map[3]) {
                    self.actors[slot].battle_reaction = Some(4);
                }
            }
            // Otherwise the knockdown holds its final keyframe.
            return;
        }
        // Both hand-offs to idle are retail commits of a staged `0`, so each
        // runs the commit's idle fade re-raise (`0x8004B6A4..0x8004B6DC`):
        // the monster that rose for a Seru absorb goes back into the fade
        // when its get-up ends.
        if idle {
            Self::release_battle_reaction_to_idle(&mut self.actors[slot]);
            self.commit_sustained_teardown(slot, 0);
            self.raise_absorb_idle_fade(slot, 0);
            return;
        }
        match self.actors[slot].battle_reaction_next.take() {
            // `+0x1DA = 0` is the idle loop (an actor whose `+0x1F2` names
            // no get-up entry): the reaction channel lets go.
            Some(0) => {
                Self::release_battle_reaction_to_idle(&mut self.actors[slot]);
                self.commit_sustained_teardown(slot, 0);
                self.raise_absorb_idle_fade(slot, 0);
            }
            Some(next) => {
                if !self.commit_battle_reaction_entry(slot, next) {
                    // No playable clip (Terra's empty `7` / `8` streams): the
                    // downed actor keeps the finished frame it has.
                    if !(playing == 4 && hp_zero) {
                        Self::release_battle_reaction_to_idle(&mut self.actors[slot]);
                    }
                }
            }
            // Entry 8 re-commits itself: `+0x1DA` still reads 8.
            None if playing == 8 => {
                self.commit_battle_reaction_entry(slot, PARTY_DOWNED_LOOP_ENTRY);
            }
            // A dead actor whose chain has nowhere to go holds its frame.
            None if playing == 4 && hp_zero => {}
            None => {
                Self::release_battle_reaction_to_idle(&mut self.actors[slot]);
                self.commit_sustained_teardown(slot, 0);
            }
        }
    }

    /// One more on party seat `seat`'s Monsters Defeated word (record
    /// `+0x9C`, `lw` / `addiu 1` / `sw 0x664` off `0x80084140` indexed by
    /// `0x8007BD10[seat]`). Two kinds of site make the store: the death arm
    /// above, and the instant-kill arms of the cast modules
    /// (`World::credit_cast_kill`). A seat past the party has no record.
    pub(in crate::world) fn credit_monster_defeated(&mut self, seat: u8) {
        if seat >= self.party.party_count {
            return;
        }
        let rslot = self.party_roster_slot(usize::from(seat));
        if let Some(rec) = self.party.roster.members.get_mut(rslot) {
            let mut r = rec.battle_records();
            r.monsters_defeated = r.monsters_defeated.wrapping_add(1);
            rec.set_battle_records(r);
        }
    }

    /// Put a member brought back with HP into the fade that stands it up:
    /// the applier's revive arm stores `+0x21C = 2` (`0x800410C0..
    /// 0x800410D0`). The body keeps its kneel, additive and draining to black
    /// at `8` a frame step, and the tint tick's party reset then stages the
    /// idle ([`Self::stand_revived_party_member`]), which rises out of black.
    /// A Phoenix recording holds Noa's clip `8` for `116` vsyncs past the
    /// revive. A no-op for a seat still at zero HP.
    ///
    /// REF: FUN_800402F4, FUN_80050120 (arm 2)
    pub(in crate::world) fn raise_revival_fade(&mut self, slot: usize) {
        if let Some(a) = self.actors.get_mut(slot)
            && a.battle.hp != 0
        {
            a.battle.render_flag = legaia_engine_battle_vm::battle_formulas::STATE_DEFEAT_FADE;
        }
    }

    /// Stand a revived party member back up: release the downed chain
    /// (`4 -> 7 -> 8`, whose entry `8` re-commits itself for as long as
    /// `+0x1DA` reads 8) and drop the tag-8 root latch, so the idle restore
    /// resumes the loop on the next anim tick. Retail's is the revival fade's
    /// end, `+0x1DA = 0` with `+0x1DC = 1` (`0x80050344..0x80050354`).
    ///
    /// A member left kneeling costs the fight: the kneel's pose centroid puts
    /// the body pair (`+0x3C`/`+0x40`, what the range law measures) some 300
    /// units off its live pair, and a monster's attack short step `0x19`
    /// walks at the live pair with no timeout. A no-op for a monster, a
    /// living actor that is not kneeling, or an actor still at zero HP.
    ///
    /// REF: FUN_80050120, FUN_8004AD80 (the chain this releases)
    pub fn stand_revived_party_member(&mut self, slot: usize) {
        let Some(a) = self.actors.get_mut(slot) else {
            return;
        };
        if a.battle_monster_id.is_some() || a.battle.hp == 0 {
            return;
        }
        let downed = matches!(
            a.battle_reaction,
            Some(4 | PARTY_DOWNED_ENTRY | PARTY_DOWNED_LOOP_ENTRY)
        );
        if !downed && !a.battle.flag_bits.has(ANIM_FLAG_ROOT_LATCH) {
            return;
        }
        Self::end_battle_reaction(a);
        a.battle.flag_bits.clear(ANIM_FLAG_ROOT_LATCH);
        // The kneel played on the reaction channel, so the pose byte may
        // still name idle; forget it so the idle loop is re-installed.
        a.battle_pose = None;
        if a.battle_action_clips.is_some() {
            self.apply_battle_pose(
                slot,
                legaia_engine_battle_vm::battle_action::Pose::Idle as u8,
            );
        }
    }

    /// Cut a living seat's reaction clip for its idle, as a staged `0` with
    /// the `+0x1DC` bump cuts whatever plays on retail's one clip channel:
    /// the channel is released, and the idle's own entry (clip, effect
    /// script, cue track) goes back in. A downed seat keeps the pose it fell
    /// to, and a seat with no reaction playing is left alone.
    ///
    /// The cut is counted as a commit, so the seat's slice skips that pass's
    /// advance ([`Self::tick_battle_animations_walk_of`]'s `fresh_from_hit`):
    /// retail's module only stages the byte, and the node tick advances the
    /// outgoing clip, takes the bit-0 cut (`0x800478EC..0x800478F8`) and
    /// commits (`0x80047A3C`), whose `FUN_8004AD80` zeroes the cursor, so the
    /// idle stands on keyframe 0 for the pass and advances from the next.
    /// `chitei2_cort_pre_mystic_circle`'s party: the recording holds each
    /// seat's idle at cursor `0` for the pass after its reaction's `368`;
    /// uncounted, the engine's idles stood a pass ahead through the rest of
    /// the cast.
    ///
    /// The cut also steps the body along its facing by the outgoing entry's
    /// `+0x0E`, pro-rated by the frame it lands on
    /// ([`Self::outgoing_clip_cut`]): the same recording's members stand
    /// that much off their get-ups' roots from the release on.
    // PORT: FUN_80047430 (`0x800478EC..0x80047A44`, the bit-0 cut behind the advance)
    pub(in crate::world) fn cut_battle_reaction_to_idle(&mut self, slot: usize) {
        if self
            .actors
            .get(slot)
            .is_none_or(|a| a.battle_reaction.is_none() || a.battle.hp == 0)
        {
            return;
        }
        self.walk_outgoing_clip(slot);
        let cut = self.outgoing_clip_cut(slot);
        let a = &mut self.actors[slot];
        Self::end_battle_reaction(a);
        a.battle_pose = None;
        a.battle_clip_commits = a.battle_clip_commits.wrapping_add(1);
        self.commit_sustained_teardown(slot, 0);
        if self.actors[slot].battle_action_clips.is_some() {
            self.apply_battle_pose(
                slot,
                legaia_engine_battle_vm::battle_action::Pose::Idle as u8,
            );
        }
        self.step_clip_cut(slot, cut);
    }

    /// A reaction clip's natural end handing the seat back to its idle:
    /// the channel is released and the idle's commit runs the commit's
    /// unconditional rate decay (`0x8004B080..0x8004B090`), as every other
    /// commit does. A party seat a cast module left at `2` gets up and then
    /// idles at `4` until the Done band's restore: Stone Circle's recording
    /// reads `4` on each seat from the pass its knockdown chain ends in
    /// `0x71`, and Final Crisis's arm 6 and the Rogue strikes' `0x71` the
    /// same.
    fn release_battle_reaction_to_idle(a: &mut Actor) {
        Self::end_battle_reaction(a);
        a.battle.anim_rate =
            legaia_engine_battle_vm::battle_anim_rate::commit_rate_decay(a.battle.anim_rate);
    }

    /// Release the reaction channel; the idle restore resumes the loop.
    fn end_battle_reaction(a: &mut Actor) {
        a.battle_reaction = None;
        a.battle_reaction_entry = None;
        a.battle_reaction_next = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn releases(world: &mut World) -> usize {
        std::mem::take(&mut world.audio.sfx_ring_ops)
            .iter()
            .filter(|op| {
                matches!(
                    op,
                    legaia_engine_system::sound_state::SfxRingOp::ReleaseSustained
                )
            })
            .count()
    }

    /// A reaction's hand-off to idle is a commit of `0` against the
    /// reaction's latched entry, so it runs the sustained-cue teardown
    /// (`0x8004AE54..0x8004AE68`): `theeder_summon_mid_cast`'s first victim
    /// returning to idle releases the `0x27A` its knockdown rang. A second
    /// commit of the same id does not.
    #[test]
    fn a_reactions_hand_off_to_idle_runs_the_teardown() {
        let mut world = World {
            party: legaia_engine_menus::party_state::PartyState {
                party_count: 1,
                ..Default::default()
            },
            ..World::default()
        };
        let m = &mut world.actors[1];
        m.active = true;
        m.battle_monster_id = Some(10);
        m.battle_action_clips = Some(std::sync::Arc::new(vec![None; 8]));
        m.battle.hp = 5;
        m.battle_commit_latch = 4;
        m.battle_reaction = Some(4);
        m.battle_reaction_entry = Some(4);
        m.battle_reaction_next = Some(0);
        world.finish_battle_reaction(1, 3);
        assert_eq!(releases(&mut world), 1);
        assert_eq!(world.actors[1].battle_commit_latch, 0);
        world.commit_sustained_teardown(1, 0);
        assert_eq!(releases(&mut world), 0);
        world.commit_sustained_teardown(1, 3);
        assert_eq!(releases(&mut world), 1);
    }

    /// A dead monster's knockdown end stages its own id unless `+0x1DC`
    /// bit 2 survived into the knockdown, so only then does the death arm's
    /// commit release a held sustained run; the held knockdown's later
    /// passes release nothing.
    #[test]
    fn a_dead_monsters_knockdown_end_releases_only_behind_bit_2() {
        let mut world = World {
            party: legaia_engine_menus::party_state::PartyState {
                party_count: 1,
                ..Default::default()
            },
            ..World::default()
        };
        let m = &mut world.actors[1];
        m.active = true;
        m.battle_monster_id = Some(10);
        m.battle_action_clips = Some(std::sync::Arc::new(vec![None; 8]));
        m.battle.hp = 0;
        m.battle_commit_latch = 4;
        world.finish_battle_reaction(1, 4);
        assert_eq!(releases(&mut world), 0);
        world.actors[1].battle.flag_bits = ActorFlags(ANIM_FLAG_IDLE_AT_END);
        world.finish_battle_reaction(1, 4);
        assert_eq!(releases(&mut world), 1);
        world.finish_battle_reaction(1, 4);
        assert_eq!(releases(&mut world), 0);
    }

    /// The monster-death arm puts the body into the defeat fade
    /// (`+0x21C = 2` at `0x8004B66C`), from the neutral word the engine's
    /// resting `0` stands for, so the tint SM walks it to black and the
    /// body drops - the "node gone" retail's case 8 tests.
    #[test]
    fn a_dead_monster_enters_the_defeat_fade() {
        let mut world = World {
            party: legaia_engine_menus::party_state::PartyState {
                party_count: 1,
                ..Default::default()
            },
            ..World::default()
        };
        let m = &mut world.actors[1];
        m.active = true;
        m.battle_monster_id = Some(10);
        m.battle_action_clips = Some(std::sync::Arc::new(vec![None; 8]));
        m.battle.hp = 0;
        world.finish_battle_reaction(1, 4);
        let b = &world.actors[1].battle;
        assert_eq!(
            b.render_flag,
            legaia_engine_battle_vm::battle_formulas::STATE_DEFEAT_FADE
        );
        assert_eq!(
            b.render_color,
            legaia_engine_battle_vm::battle_formulas::TINT_NEUTRAL
        );
        // A living monster's knockdown end does not.
        world.actors[1].battle.render_flag = 0;
        world.actors[1].battle.hp = 5;
        world.finish_battle_reaction(1, 4);
        assert_eq!(world.actors[1].battle.render_flag, 0);
    }

    /// The arm re-runs on every pass a finished knockdown holds; a body the
    /// fade has walked to black stays black instead of re-entering at
    /// neutral (which restarted the fade forever).
    #[test]
    fn a_faded_monster_is_not_restamped_neutral() {
        let mut world = World {
            party: legaia_engine_menus::party_state::PartyState {
                party_count: 1,
                ..Default::default()
            },
            ..World::default()
        };
        let m = &mut world.actors[1];
        m.active = true;
        m.battle_monster_id = Some(10);
        m.battle_action_clips = Some(std::sync::Arc::new(vec![None; 8]));
        m.battle.hp = 0;
        world.finish_battle_reaction(1, 4);
        world.actors[1].battle.render_color = 0;
        world.finish_battle_reaction(1, 4);
        assert_eq!(world.actors[1].battle.render_color, 0);
    }

    /// An object a cast module moved onto a channel stands on that channel's
    /// pose of the clip shown, never on the clip before's.
    #[test]
    fn a_moved_object_follows_its_channel() {
        use crate::world::actors::battle_anim::place_channel_object;
        let part = |x: i16| ([x, 0, 0], [0i16, x, 0]);
        let mut pose = legaia_anm::PoseFrame {
            // Two parts of the committed clip, then an object kept from the
            // pose before it.
            bone_outputs: vec![part(1), part(2), part(90)],
            factor: 0,
            finished: false,
        };
        place_channel_object(&mut pose, Some((1, 2)));
        assert_eq!(pose.bone_outputs, vec![part(1), part(2), part(2)]);
        // Past the pose's end it gets an entry.
        place_channel_object(&mut pose, Some((0, 4)));
        assert_eq!(pose.bone_outputs.len(), 5);
        assert_eq!(pose.bone_outputs[4], part(1));
        place_channel_object(&mut pose, None);
        assert_eq!(pose.bone_outputs.len(), 5);
    }
}

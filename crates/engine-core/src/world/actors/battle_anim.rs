//! Battle actor animation: the per-frame battle animation tick, staged clip
//! commits at clip boundaries, reaction queueing and the battle pose apply.

use super::*;
use legaia_engine_mode::mode::SceneMode;

/// Slots the per-actor pose ring keeps: retail's 32-frame ring
/// ([`legaia_engine_battle::battle_afterimage::HISTORY_DEPTH`]) at up to
/// four vsyncs a frame, since the per-vsync cadence pushes a slot a vsync
/// (`World::ghost_ring_slots_per_frame`).
/// Display frames past a `+0x87` commit at which the dealt track coin is
/// read (`World::dealt_track_coin`): a replay's commit lands within a few
/// frames of retail's, and an art's next `+0x87` commit is tens of frames on.
const DEALT_COIN_LOOKAHEAD: u64 = 8;
const BATTLE_POSE_HISTORY_SLOTS: usize = legaia_engine_battle::battle_afterimage::HISTORY_DEPTH * 4;

/// How far a cast film's opening seat moves a one-shot clip's cursor
/// ([`World::seat_acting_clip_cursor`]): one step-`4` pass at the normal
/// rate, in sixteenths of a keyframe.
const ONE_SHOT_SEAT_REACH: i32 = 16;

impl World {
    /// The engine slots behind retail's seven battle table seats (party
    /// `0..=2`, monsters from `3`), in seat order, for a walk retail bounds at
    /// seven: a fifth monster sits at seat `7`, outside every such walk.
    pub(in crate::world) fn battle_table_seats(&self) -> Vec<usize> {
        let seats = legaia_engine_battle_vm::battle_slot::SeatMap::new(self.party.party_count);
        (0..7u8)
            .filter_map(|r| seats.engine(r).map(usize::from))
            .filter(|&e| e < self.actors.len())
            .collect()
    }

    /// What a frame of seated clip cursors moves with them, re-derived the
    /// way the pass that poses the bodies derives it: every body pair
    /// `+0x3C..+0x40` (the live pair plus the new pose's centroid) and the
    /// Mystic Shield, which sits on the first monster seat's pair.
    ///
    /// The shield stands on its seat's pair of the pass before the seated
    /// one ([`Self::settle_mystic_shield_a_pass_back`]).
    pub fn settle_seated_clips(&mut self) {
        self.refresh_battle_body_pairs();
        if self.mode == SceneMode::Battle {
            self.tick_dohati_growth();
            self.settle_mystic_shield_a_pass_back();
        }
    }

    /// Put a party member at zero HP on its downed kneel - entry `8`, which
    /// re-commits itself at every natural end
    /// ([`legaia_engine_battle_loop::clip_ladder::PARTY_DOWNED_LOOP_ENTRY`]) - when
    /// it is not there already. A seat that lands a member's HP at zero
    /// skips the knockdown chain (`4 -> 7 -> 8`) that leads there, and a
    /// capture of a downed member holds `+0x1D9 = +0x1DA = 8`. Returns
    /// whether the member kneels. A no-op for a monster or a living member.
    pub fn seat_downed_kneel(&mut self, slot: usize) -> bool {
        self.actors.get(slot).is_some_and(|a| a.battle.hp == 0) && self.seat_kneel_clip(slot)
    }

    /// [`Self::seat_downed_kneel`] whatever the member's HP. A capture can
    /// hold a member on entry `8` with HP: nothing stages the idle when HP
    /// lands without the revive arm's fade (`battle_noaru_approach_m179_06040405`:
    /// Gala at `1956` of `1956`, `+0x1D9 = +0x1DA = 8`).
    fn seat_kneel_clip(&mut self, slot: usize) -> bool {
        use legaia_engine_battle_loop::clip_ladder::PARTY_DOWNED_LOOP_ENTRY;
        let Some(a) = self.actors.get(slot) else {
            return false;
        };
        if a.battle_monster_id.is_some() {
            return false;
        }
        if a.battle_reaction == Some(PARTY_DOWNED_LOOP_ENTRY) {
            return true;
        }
        let kneels = self.commit_battle_reaction_entry(slot, PARTY_DOWNED_LOOP_ENTRY);
        if kneels {
            // The kneel's pose centroid moves the body pair `+0x3C..+0x40`
            // the framings and the range law read.
            self.refresh_battle_body_pairs();
        }
        kneels
    }

    /// Carry a body still falling on its knockdown on to the get-up the
    /// capture shows it rising on: when slot `slot` plays its knockdown
    /// entry `+0x1F1` on the reaction channel and the capture's `+0x1D9`
    /// names its get-up entry `+0x1F2`, run the knockdown's natural end - the
    /// anim tick's end-of-clip path and the commit after it, which for a
    /// monster at HP `0` is the death arm (`+0x21C = 2`, the spoils, and with
    /// a Seru staged in `ctx[+0x269]` the get-up `0x8004B688..0x8004B6A0`).
    /// The reaction starts on the hit, which the replay lands on its own
    /// clock, so the knockdown the replay struck may still be falling where
    /// retail's has ended (`rim_elm_gimard_seru_capture_before`: retail's
    /// Gimard sixteen keyframes into the get-up, the replay's two short of
    /// the knockdown's end). A no-op on any other pairing.
    ///
    /// REF: FUN_80047430 (`0x80047B30..0x80047B58`), FUN_8004AD80
    fn seat_knockdown_end(&mut self, slot: usize, clip: u8) {
        let Some(map) = self.battle_reaction_map(slot) else {
            return;
        };
        let (knockdown, getup) = (map[2], map[3]);
        let Some(a) = self.actors.get(slot) else {
            return;
        };
        if getup == 0
            || clip != getup
            || knockdown == getup
            || a.battle_reaction != Some(4)
            || a.battle_reaction_entry != Some(knockdown)
        {
            return;
        }
        self.finish_battle_reaction(slot, 4);
        // The passes retail ran since then ran the presentation tick's arm 2
        // on the body each time (`0x80050230..0x80050244`): blend `0x1000`
        // and `0x81000000` in the mode word, the additive draw the capture
        // shows. Its lanes hold while the get-up plays (the arm's fade gate
        // compares the committed entry against the knockdown).
        if let Some(a) = self.actors.get_mut(slot)
            && a.battle.render_flag == legaia_engine_battle_vm::battle_formulas::STATE_DEFEAT_FADE
        {
            a.battle.render_blend = legaia_engine_battle_vm::battle_formulas::TINT_BLEND_FULL;
            a.battle.flag_word |= 0x8100_0000;
        }
    }

    /// Open the next battle frame `left` display ticks from now, keeping the
    /// current frame's id and step: a cast film's gate seat
    /// (`LEGAIA_DIAG_CAST_SEQ_PASS_LEFT`). A recording starts at its save,
    /// anywhere inside the state's frame, while the engine's gate tick has
    /// just opened one: `battle_garmel_party_gala_thunder_punch_open`'s next
    /// pass shows on its third vsync, the engine's on its fourth tick, and
    /// every pass after it stood a vsync behind retail's. A harness seat: no
    /// play path calls it. Returns whether it seated.
    pub fn seat_battle_frame_phase(&mut self, left: u8) -> bool {
        let clock = self.battle.frame_clock;
        let span = clock.span();
        let left = u64::from(left);
        if left == 0 || left >= span {
            return false;
        }
        let now = self.clock.display_frames;
        let Some(origin) = now.checked_sub(span - left) else {
            return false;
        };
        // The clock's own re-anchor keeps the id of the frame the anchor
        // tick falls in: anchor on `now` first (the current id), then move
        // the anchor back to where a frame of this span opening on it ends
        // `left` ticks from now. Each re-anchor takes a different overrun
        // than the clock holds, so both land.
        let extra = clock.span_extra;
        let mut c = clock;
        c.retime_span(now, extra.wrapping_add(1));
        c.retime_span(origin, extra);
        if c.frame_of(now) != clock.frame_of(now)
            || c.frame_of(now + left) != clock.frame_of(now) + 1
        {
            return false;
        }
        self.battle.frame_clock = c;
        true
    }

    /// Land battle slot `slot`'s playing clip on the node cursor `+0x68` a
    /// capture held (12.4 sixteenths of a keyframe), re-posing it there -
    /// when the slot plays the clip the capture's `+0x1D9` names. Returns
    /// whether it landed. A capture seat: the replay reaches the capture's
    /// phase on its own clock, so an idle loop stands at whatever phase that
    /// clock left it rather than retail's. `cursor` may sit below zero (the
    /// displayed frame from before the loop's last wrap).
    pub fn seat_battle_clip_cursor(&mut self, slot: usize, clip: u8, cursor: i32) -> bool {
        // A win pose is a one-shot no seed placed: it starts on the victory
        // sequence's own commit and plays through the results hold, so its
        // cursor is time like an idle's.
        let posing = self.battle.victory.is_some();
        self.seat_clip_cursor(slot, clip, cursor, posing)
    }

    /// [`Self::seat_battle_clip_cursor`] that lands a one-shot clip too: a
    /// cast film's opening seat (`LEGAIA_DIAG_CAST_SEQ_SEAT_CURSOR`) stands
    /// the acting body on the state's own RAM cursor, and the cast clip it
    /// plays there is a one-shot the replay committed on its own clock.
    /// Refused as a still's seat is, Caruban's Fire Breath clip `9` opened
    /// its film a step-`2` pass ahead of retail's (`48` against `40`), and
    /// case `0xA`'s yaw, which reads the cursor, ran `15` units ahead.
    pub fn seat_acting_clip_cursor(&mut self, slot: usize, clip: u8, cursor: i32) -> bool {
        self.seat_clip_cursor(slot, clip, cursor, true)
    }

    /// Seat battle slot `slot`'s walk cursors over its committed clip: the
    /// effect-script record cursor (`+0x1F5`, [`Actor::battle_effect_cursor`])
    /// and the cue-track cursor (`+0x1F6`, [`Actor::battle_anim_cue_cursor`]),
    /// as a state's RAM holds them beside the clip cursor a film seats
    /// ([`Self::seat_acting_clip_cursor`]). A replay that reached the gate
    /// with its clip cursor past the state's has walked records and cues the
    /// state's walks have not; seated back on the clip cursor alone, those
    /// never fire again. A harness seat.
    pub fn seat_battle_walk_cursors(&mut self, slot: usize, effect: u8, cue: u8) {
        if let Some(a) = self.actors.get_mut(slot) {
            a.battle_effect_cursor = effect;
            a.battle_anim_cue_cursor = cue;
        }
    }

    /// Seat battle slot `slot`'s walk cursors where its looping clip's own
    /// cursor implies they stand: past every effect-script record and cue the
    /// walks reach by that keyframe since the loop's start (the frame gate
    /// `frame + 1 < rec.frame` of `FUN_801DEA50`, `frame < cue.frame` of
    /// `FUN_800508DC`). For a film whose recording names the clip cursors
    /// alone: seated from keyframe `4` onto `25`, `deene_garnet_pre_heal`'s
    /// Neo Bison shed on the film's first pass the two puffs its loop had shed
    /// already. A harness seat.
    // REF: FUN_801DEA50, FUN_800508DC
    pub fn seat_battle_walk_cursors_on_loop(&mut self, slot: usize) {
        use legaia_engine_battle::anim_cue::{ANIM_CUE_TRACK_LEN, ANIM_CUE_TRACK_OFFSET};
        use legaia_engine_effects::action_effect_script as fx;
        let Some(a) = self.actors.get(slot) else {
            return;
        };
        let (Some(player), Some(head)) = (
            a.battle_animation.as_ref().filter(|p| p.is_looping()),
            a.battle_effect_script.as_ref(),
        ) else {
            return;
        };
        let frame = player.cursor_sixteenths() >> 4;
        let effect = (0..fx::MAX_CURSOR)
            .take_while(|&k| {
                fx::EffectRecord::at(head, k)
                    .is_some_and(|r| r.frame != 0 && frame + 1 >= u16::from(r.frame))
            })
            .count() as u8;
        let cue = (0..usize::from(ANIM_CUE_TRACK_LEN))
            .take_while(|k| {
                let o = ANIM_CUE_TRACK_OFFSET + k * 4;
                head.get(o..o + 4).is_some_and(|b| {
                    let (at, id) = (
                        u16::from_le_bytes([b[0], b[1]]),
                        u16::from_le_bytes([b[2], b[3]]),
                    );
                    id != 0 && frame >= at
                })
            })
            .count() as u8;
        self.seat_battle_walk_cursors(slot, effect, cue);
    }

    /// The inverse of [`Self::seat_downed_kneel`]: a living party member on
    /// the downed loop goes back to its idle. A film's gate stands up a
    /// member the replay's lead-in felled and the capture holds alive by
    /// landing the capture's HP, and the kneel re-commits itself at every
    /// natural end, so nothing else would end it. Called
    /// only where the capture's `+0x1D9` reads `0`. A harness seat.
    fn release_revived_kneel(&mut self, slot: usize) {
        use legaia_engine_battle_loop::clip_ladder::PARTY_DOWNED_LOOP_ENTRY;
        let Some(a) = self.actors.get_mut(slot) else {
            return;
        };
        if a.battle_monster_id.is_some()
            || a.battle.hp == 0
            || a.battle_reaction != Some(PARTY_DOWNED_LOOP_ENTRY)
        {
            return;
        }
        a.battle_reaction = None;
        a.battle_reaction_entry = None;
        a.battle_reaction_next = None;
        self.seat_battle_setup_idle(slot);
        self.refresh_battle_body_pairs();
    }

    /// Take a monster the replay's lead-in killed back out of its death: off
    /// the knockdown it holds, out of the defeat fade (`+0x21C == 2`) and back
    /// up through the floor the fade's sink took it under
    /// (`World::tick_battle_defeat_sink`), on its idle at the neutral colour,
    /// with the death arm's `+0x1DC` bits down so a later kill runs it again.
    /// The caller lands the HP. A harness seat.
    pub fn stand_felled_monster(&mut self, slot: usize) {
        let party = usize::from(self.party.party_count);
        let Some(a) = self.actors.get_mut(slot) else {
            return;
        };
        a.battle_reaction = None;
        a.battle_reaction_entry = None;
        a.battle_reaction_next = None;
        a.battle.flag_bits = Default::default();
        // The fade raised the body's additive draw.
        a.battle.flag_word &= !0x8300_0000;
        a.battle.floor_clip = false;
        a.battle_node_colour_zero = Some(false);
        a.move_state.world_y = 0;
        a.battle.render_flag = legaia_engine_battle_vm::battle_formulas::STATE_DECAY;
        a.battle.render_blend = 0;
        a.battle.render_color = legaia_engine_battle_vm::battle_formulas::TINT_NEUTRAL;
        if let Some(r) = slot
            .checked_sub(party)
            .and_then(|m| self.battle.steal.resolved.get_mut(m))
        {
            *r = false;
        }
        self.seat_battle_setup_idle(slot);
        self.refresh_battle_body_pairs();
    }

    fn seat_clip_cursor(&mut self, slot: usize, clip: u8, cursor: i32, one_shots: bool) -> bool {
        // A party member the capture holds downed plays entry `8`, the kneel
        // that re-commits itself at every natural end
        // ([`legaia_engine_battle_loop::clip_ladder::PARTY_DOWNED_LOOP_ENTRY`]).
        // A seat lands its HP without the fall that led there, so the body
        // would stand on its idle: put it on the kneel first.
        let downed = clip == legaia_engine_battle_loop::clip_ladder::PARTY_DOWNED_LOOP_ENTRY
            && self
                .actors
                .get(slot)
                .is_some_and(|a| a.battle_monster_id.is_none());
        if downed && !self.seat_kneel_clip(slot) {
            return false;
        }
        if clip == 0 {
            self.release_revived_kneel(slot);
        }
        self.seat_knockdown_end(slot, clip);
        let Some(a) = self.actors.get_mut(slot) else {
            return false;
        };
        // A struck body plays its reaction entry on the reaction channel
        // (`+0x1D9` holds the committed entry, `World::commit_battle_reaction_entry`):
        // the capture's `+0x1D9` names it, not the staged-anim id.
        let reacting = !downed && a.battle_reaction_entry == Some(clip);
        if !downed && !reacting && a.battle.current_anim != clip {
            return false;
        }
        let Some(player) = a.battle_animation.as_mut() else {
            return false;
        };
        // Only a looping clip runs free of the phase the seed placed: a
        // one-shot (a swing, a reaction) started with its action, which the
        // seed already put where the capture's was. A looping clip wraps
        // (retail's re-commit zeroes the cursor at the stream's end), and so
        // does the self-re-committing kneel.
        //
        // A reaction is the one one-shot seated: it starts on the hit, which
        // the replay lands on its own clock, and the frame on screen is two
        // game frames older than the RAM's cursor - a knockdown moves the
        // whole body in that time (`battle_gimard_tail_fire_b`'s Vahn, still
        // upright mid-fall on the displayed frame at `72` less two frames'
        // advance, sprawled on the RAM's).
        if !player.is_looping() && !downed && !reacting && !one_shots {
            return false;
        }
        // A one-shot moves only within a pass of where the replay stands
        // ([`ONE_SHOT_SEAT_REACH`]): a state saved mid draw tick can hold an
        // after-image's older cursor in the node word, and
        // `cave01_theeder_thunderbolt`'s `8` stood its Thunderbolt `32` units
        // behind the body retail's recording shows, the cast `9` ticks long.
        if !player.is_looping()
            && one_shots
            && self.battle.victory.is_none()
            && !downed
            && !reacting
            && (i32::from(player.cursor_sixteenths()) - cursor).abs() > ONE_SHOT_SEAT_REACH
        {
            return false;
        }
        let total = (player.frame_count() * 16).max(1) as i32;
        let cursor = cursor.rem_euclid(total);
        a.pose_frame = Some(player.seat_cursor(cursor as u16));
        step_model_table(
            &mut a.battle_model_table,
            &mut a.battle_drawn_objects,
            player.variant_track(),
            player.current_frame(),
        );
        // The capture's cursor is one the node holds past its commit, so the
        // next pass advances it: a kneel or an idle the seat itself installed
        // is no fresh commit.
        let commits = a.battle_clip_commits;
        if let Some(c) = self.battle.anim_slice_commits.get_mut(slot) {
            *c = commits;
        }
        true
    }

    /// Pose battle slot `slot` on action clip `clip` at node cursor `cursor`
    /// (12.4 sixteenths of a keyframe) whatever clip it plays: the frame a
    /// capture's display shows, when the anim node committed another clip
    /// between that frame and the RAM's. The playing clip is swapped for
    /// the shown one with its cursor seated, the staged-anim and action
    /// state left as they are. A capture seat for the frame it is taken on,
    /// not a commit: no clip-tag ladder, no root step, no effect script.
    /// Returns whether it landed (`false` with no such clip).
    pub fn seat_displayed_battle_clip(&mut self, slot: usize, clip: u8, cursor: i32) -> bool {
        let Some(a) = self.actors.get_mut(slot) else {
            return false;
        };
        let Some(anim) = a
            .battle_action_clips
            .as_ref()
            .and_then(|c| c.get(usize::from(clip)))
            .and_then(|c| c.as_ref())
        else {
            return false;
        };
        let Some(mut player) = legaia_engine_battle::battle_anim::MonsterAnimPlayer::new(anim)
        else {
            return false;
        };
        let total = (player.frame_count() * 16).max(1) as i32;
        a.pose_frame = Some(player.seat_cursor(cursor.rem_euclid(total) as u16));
        step_model_table(
            &mut a.battle_model_table,
            &mut a.battle_drawn_objects,
            player.variant_track(),
            player.current_frame(),
        );
        a.battle_animation = Some(player);
        true
    }

    /// Advance the per-object battle animation of every actor carrying one,
    /// folding the result into `pose_frame`. The battle render path then
    /// deforms each actor's mesh through `tmd_to_vram_mesh_posed_rot`. Call once
    /// per battle frame (the field [`tick_actors`](Self::tick_actors) drives the
    /// ANM path instead). Unlike `tick_actors` this does not gate on `.active`,
    /// since battle-init actors keep their `tmd_binding` without the field
    /// `.active` flag.
    pub fn tick_battle_animations(&mut self) {
        self.tick_battle_animations_walk(false);
        // Off retail's cadence no pass puts the cues back in seat order.
        self.battle.cue_slices.clear();
    }

    /// [`Self::tick_battle_animations`], with each actor's hit walk and
    /// event-path commit (`World::tick_battle_hit_events_seat`) run inside
    /// its own slice of the walk when `hits` is set - retail's order, where
    /// both sit in the node's own tick `FUN_80047430` right after its
    /// advance (`0x8004787C..0x80047A44`). Returns the clip commits each
    /// actor's own slice landed (advance, natural end, staged commit, its
    /// own hit walk), per actor, against the hit walks' commits on other
    /// seats.
    pub(in crate::world) fn tick_battle_animations_walk(&mut self, hits: bool) -> Vec<bool> {
        self.tick_battle_animations_walk_of(hits, None)
    }

    /// [`Self::tick_battle_animations_walk`] over one seat alone when `only`
    /// names it: the slice a node the pass created after the walk had passed
    /// it still owes (`World::run_seat_pass_node_tick`). The pass-wide work
    /// around the slices (the impact sweep, the Mystic Shield, the colour
    /// latch) has run already and is not repeated.
    pub(in crate::world) fn tick_battle_animations_walk_of(
        &mut self,
        hits: bool,
        only: Option<usize>,
    ) -> Vec<bool> {
        let start: Vec<u32> = self.actors.iter().map(|a| a.battle_clip_commits).collect();
        let mut foreign = vec![0u32; self.actors.len()];
        // The hit and effect-script walks run only while the battle is live
        // (`DAT_8007BD71 == 0xFF`); the cue walk keeps running once the end
        // signal is up.
        let walks = self.battle_node_walk_gates();
        let hits = hits && walks.hits_and_effects;
        if self.battle.anim_slice_commits.len() != self.actors.len() {
            self.battle.anim_slice_commits = start.clone();
        }
        // The vsyncs this pass spans (`World::battle_anim_pass_vsyncs`):
        // `1` on the per-vsync cadence and from a direct call.
        let vsyncs = self.battle.anim_pass_vsyncs.max(1);
        // Commit any anim ids the SM staged this frame (idempotent - the
        // step_battle pre-step commit already handled last frame's stages).
        // On retail's cadence the commit follows the advance instead: every
        // commit `FUN_80047430` makes (the bit-0 commit-now, the bit-1 event
        // cut, the natural end) sits after the cursor advance
        // (`0x800478EC..0x80047A44`), and `FUN_8004AD80` zeroes the cursor
        // (`sh zero,0x68(s5)` at `0x8004B068`), so a clip the SM staged
        // starts the next pass at its first keyframe.
        let commit_after = self.toggles.battle_sm_frame_cadence;
        if !commit_after {
            self.commit_staged_battle_anims();
        }
        // Per-clip impact freeze/tint arms + the tint's neutral decay
        // (`FUN_8004CE2C` pass 2 / `FUN_80050120` arm 0). On the per-vsync
        // cadence both run here, ahead of the cursor advance; on retail's
        // cadence the clip arms read the cursor the advance left, ahead of
        // the draw (`World::tick_battle_clip_arms`), so a freeze they write
        // stops the next pass's step. Once a pass:
        // the template tick `FUN_8004DA00` calls the sweep once a frame
        // (`jal 0x8004CE2C` at `0x8004DC4C`) and the frame driver the tint
        // pass once (`jal 0x80050120` at `0x8004712C`), which scales its
        // eases by the frame step itself. Run once a vsync instead, Noa's
        // tag-`0x29` / `0x2D` arm drew `rand()` (`0x8004D0EC`) once a vsync
        // where retail draws once a frame, and the tint's arm 0 ran its
        // three one-phase-a-call retires up to a step's worth a pass.
        if only.is_none() {
            self.tick_battle_impact_fx();
        }
        // The tag-`0x67` arm's ribbon call, once a pass, on the game's
        // stream (`World::deal_clip_ribbon`).
        if only.is_none() && !self.toggles.battle_sm_frame_cadence {
            self.deal_clip_ribbon();
        }
        // The same pass's Mystic Shield pose and break
        // (`0x8004D534..0x8004D674`): once a pass - it counts nothing, it
        // seats the sphere and tests the break.
        // On retail's cadence the sweep's arms follow every node's tick
        // (`World::tick_battle_anim_pass`).
        if self.mode == SceneMode::Battle && only.is_none() && !self.toggles.battle_sm_frame_cadence
        {
            self.tick_dohati_growth();
            self.tick_mystic_shield();
        }
        let mut fresh = vec![false; self.actors.len()];
        if only.is_none() {
            self.battle.anim_slice_skipped.clear();
            self.battle
                .anim_slice_skipped
                .resize(self.actors.len(), false);
        }
        for i in 0..self.actors.len() {
            if only.is_some_and(|o| o != i) {
                continue;
            }
            self.note_cue_slice(i);
            fresh[i] = self.actors[i].battle_clip_commits
                != self.battle.anim_slice_commits.get(i).copied().unwrap_or(0);
            // A seat past the party with a zero colour word does not tick at
            // all (`lw v0,0x74(s5)`, the low 24 bits, `beq v0,zero,0x800480B0`
            // at `0x800474D4..0x800474E0`): no advance, no commit, no clip
            // cue. A row parked under the hide holds its clip with no sound
            // (Palma's flinch), and a creature hidden on its seat holds its
            // first frames until a module shows it (Terra's arms 3..6).
            // The test heads the tick, so a finished clip's natural end waits
            // behind it too: a corpse lifted out of black (Cort's form change
            // clears `+0x21C`) draws one lit pass before the end's commit
            // puts it back into the fade (`0x8004B66C`).
            // PORT: FUN_80047430 (`0x800474D4..0x800474E0`, the zero-colour skip)
            if self.battle_node_tick_skipped(i) {
                // The pass's root motion is skipped with it
                // (`BattleState::anim_slice_skipped`).
                if let Some(s) = self.battle.anim_slice_skipped.get_mut(i) {
                    *s = true;
                }
                continue;
            }
            // This slice's tail copies the seat's heading into its node
            // (`0x80048084..0x800480A0`), which the skip above jumps.
            if only.is_none() {
                if let Some(h) = self.battle.node_yaw_hold.get_mut(i) {
                    *h = None;
                }
                if let Some(h) = self.battle.node_place_hold.get_mut(i) {
                    *h = None;
                }
            }
            // Hit-reaction chaining first: a finished reaction clip takes the
            // natural-end path and the next commit's reaction arms - the
            // `FUN_8004AD80` clip-tag ladder's staged entry (get-up behind a
            // knockdown, a downed party member's `7` -> `8` chain) and the
            // monster-death arm (`world::battle::clip_ladder`).
            let finished = {
                let a = &self.actors[i];
                match (a.battle_reaction, &a.battle_animation) {
                    (Some(tag), Some(p)) if p.finished() => Some(tag),
                    _ => None,
                }
            };
            if let Some(tag) = finished {
                self.finish_battle_reaction(i, tag);
            }
            self.finish_staged_clip(i);
            // A Stone or Numb body on its idle stands frozen: the tick skips
            // the whole advance (`0x80047638..0x800476D4`, jumping to the
            // epilogue at `0x800480B0`).
            // PORT: FUN_80047430 (`0x80047638..0x800476D4`, the frozen idle)
            if self.battle_seat_frozen_idle(i) {
                self.finish_battle_node_slice(i, commit_after, hits, &mut foreign);
                continue;
            }
            // A module's bump the skip held (`CastFxState::module_bump_deferred`)
            // commits on the first tick that runs.
            // PORT: FUN_80047430 (`0x800478EC..0x800478F8`, the bit-0 commit once the tick runs)
            // The commit sits behind the tick's advance (`0x800478EC`, past
            // the walks at `0x800478A8..0x800478E8`) and zeroes the cursor, so
            // the clip draws its first keyframe on this pass and advances on
            // the next, like any commit staged ahead of the slice: Evil Seru
            // Magic's arm 21 shows Cort and stages idle with the bump, and the
            // recording holds clip `0` at cursor `0` on the pass the hide lets
            // the tick run, `8` the pass after. Advanced here, Cort's idle
            // stood `8` ahead through the rest of the cast.
            if i < 8 && self.casting.module_bump_deferred & (1 << i) != 0 {
                self.casting.module_bump_deferred &= !(1 << i);
                self.walk_outgoing_clip(i);
                self.commit_staged_battle_anim_at_boundary(i);
                if let Some(f) = fresh.get_mut(i) {
                    *f = true;
                }
            }
            self.stamp_rage_delegation(i);
            // The decoder's last-frame tween reads the clip queued behind
            // this one; recompute it before the step, like the draw that
            // follows the tick in retail.
            let tween = self.battle_tween_target(i);
            let seru_staged = self.battle_ctx.absorbed_seru != 0;
            static CREATURE_DIAG: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            let creature_diag = *CREATURE_DIAG
                .get_or_init(|| std::env::var_os("LEGAIA_DIAG_CREATURE_ANIM").is_some())
                && self.casting.summon_actor_slot == Some(i as u8);
            let creature_channel = self
                .casting
                .creature_channel_object
                .filter(|_| self.casting.summon_actor_slot == Some(i as u8));
            let module_phase = self.casting.module_phase;
            let mirrors_loop = self.mirrors_loop_counter(i);
            // A clip committed on this seat since its own slice of the last
            // walk (the SM's pass, a cast module's seat write, another
            // seat's hit walk) is, in retail, only staged there - `+0x1DA`
            // with `+0x1DC` bit 0 (the damage arm, `FUN_800402F4`
            // `0x80042118..0x80042170`; the module bump) - and this seat's
            // own tick advances first and then commits it, zeroing the
            // cursor (`sh zero,0x68` at `0x8004B068`), so the clip starts the
            // next pass on its first keyframe. The engine installed it
            // already, so this pass's advance is skipped.
            let fresh_from_hit = commit_after && fresh.get(i).copied().unwrap_or(false);
            let slowed_idle = self.battle_seat_slowed_idle(i);
            let creature_seat = self.casting.summon_actor_slot == Some(i as u8);
            // The HP word the natural end's step tests (`lhu v0,0x14c(s2)`
            // at `0x80047A8C`): the creature's is its record's.
            let hp_word = self.battle_hp_word(i);
            let commits_at_advance = self.actors[i].battle_clip_commits;
            // A byte staged under `+0x1DC` bit 0 is cut in before the
            // natural-end test (`0x800478F4` branches to the commit at
            // `0x80047940`, which falls into `0x80047A48` on the clip it just
            // installed), so a loop crossing its end on that pass is not
            // re-committed ([`Self::loop_cut_locked`] is the lock that refuses
            // the cut).
            // PORT: FUN_80047430 (`0x800478F4..0x80047A48`, the bit-0 cut ahead of the natural end)
            let cut_first = commit_after
                && self.actors[i]
                    .battle
                    .flag_bits
                    .has(legaia_engine_battle_vm::battle_action::ActorFlags::WINDUP_DONE)
                && !self.loop_cut_locked(i);
            // A reaction's cut stands there too, and takes the end's
            // displacement itself (`World::commit_staged_battle_reaction`).
            let reaction_cut = commit_after && self.reaction_cuts_ahead_of_end(i);
            let actor = &mut self.actors[i];
            if let Some(player) = &mut actor.battle_animation {
                player.set_tween_target(tween);
            }
            let mut looped_recommit = false;
            // The keyframe the effect-script and cue walks read
            // ([`MonsterAnimPlayer::walked_frame`] on the crossing tick, else
            // the cursor).
            let mut walk_frame = None;
            let mut slice_natural_end = false;
            let mut end_step: Option<(i16, i16)> = None;
            let frame = if let Some(player) = &mut actor.battle_animation {
                let before = player.current_frame();
                // Retail rate law (`FUN_80047430`): the cursor advance
                // scales by the per-actor anim-rate byte `+0x21D` - the
                // arts slow-motion channel - and a Slowed actor's idle runs
                // at half the shift (`>> 2` vs `>> 1`).
                let rate = if fresh_from_hit {
                    legaia_engine_battle_vm::battle_anim_rate::AnimRate(
                        legaia_engine_battle_vm::battle_anim_rate::RATE_FROZEN,
                    )
                } else {
                    actor.battle.anim_rate
                };
                let mut pose = player.tick_rated_vsyncs(rate, slowed_idle, vsyncs);
                // The decoder fills the pose pool `ctx+0x6F4` as far as the
                // stream's part count and the draw reads an entry per mesh
                // object: a clip with fewer parts than the model leaves its
                // extra objects on the last pose written (Ozma's clip 3 has 15
                // parts over 21 objects, and a RAM image's entries 15..20 hold
                // still across the clip).
                if let Some(prev) = actor.pose_frame.as_ref() {
                    let n = pose.bone_outputs.len();
                    if let Some(rest) = prev.bone_outputs.get(n..) {
                        pose.bone_outputs.extend_from_slice(rest);
                    }
                }
                place_channel_object(&mut pose, creature_channel);
                let after = player.current_frame();
                // The window arm's counter store (`actor+0x21B = +0x176 >> 4`,
                // `0x800477E8` / `0x8004783C`) - mirrored for the summon
                // creature, whose `+0x21B` the cast modules read.
                // PORT: FUN_80047430 (`0x80047768..0x8004783C`, the `+0x21B` store)
                if player.take_loop_store() && mirrors_loop {
                    actor.battle.hit_count_bound = player.loop_cycles_remaining();
                }
                // `LEGAIA_DIAG_CREATURE_ANIM=1`: one line per tick for the
                // summon creature's clip, rate and frame.
                if creature_diag {
                    eprintln!(
                        "[creature-anim] slot={i} phase={} cur={} queued={} rate={} frame={after} pos={:?} colour={:#x} tint={} facing={}",
                        module_phase,
                        actor.battle.current_anim,
                        actor.battle.queued_anim,
                        rate.get(),
                        [
                            actor.move_state.world_x,
                            actor.move_state.world_y,
                            actor.move_state.world_z
                        ],
                        actor.battle.render_color,
                        actor.battle.render_flag,
                        actor.battle.facing_angle,
                    );
                }
                // The natural end's displacement: the actor steps along its
                // facing by the committed entry's `+0x0E` - the distance the
                // last frame's tween carried the body in model Z - unless the
                // root latch (`+0x1DC` bit 3) is up, or the actor is down with
                // no Seru staged (`0x80047A68..0x80047B2C`; the `+0x228` byte
                // it also tests has no store in the dump corpus and is taken
                // as clear).
                // PORT: FUN_80047430 (`0x80047A68..0x80047B2C`)
                let natural_end = player.take_natural_end();
                slice_natural_end = natural_end;
                if natural_end && !reaction_cut {
                    let step = player.end_root_step();
                    if legaia_engine_battle_vm::battle_action::motion::natural_end_steps(
                        step,
                        actor.battle.flag_bits.0,
                        hp_word,
                        seru_staged,
                    ) {
                        let (sin, cos) =
                            legaia_engine_system::trig::trig12(actor.battle.facing_angle);
                        let (dx, dz) =
                            legaia_engine_battle_vm::battle_action::motion::end_root_step(
                                sin, cos, step,
                            );
                        end_step = Some((dx as i16, dz as i16));
                    }
                }
                // History-ring push (retail `FUN_80047430`
                // `0x80047E58..0x80048060`): slot 0 takes this frame's pose
                // + position; the arts after-image walk samples it. The
                // ring id is retail's own: a party seat stamps the
                // committed dynamic slot `+0x1D9` (`0x80047FCC`), a monster
                // seat stamps the committed record's `+0x77` byte `+ 0x10`,
                // or `0x11` when the record's `+0x87` solo byte is `1`
                // (`0x80048044..0x80048060`); the walk draws ids `>= 0x11`.
                // Both are read off the playing clip's own disc bytes - the
                // engine's staging / reaction state is not consulted, because
                // retail never consults it (gating on "is a clip staged"
                // ghosted every monster on every frame of its approach walk
                // and its idle loop after it: the permanent yellow halo).
                let clip_key = player.attach_key();
                // The party rule keys on the seat (`sltiu v0,s1,3` at
                // `0x80047F10`): a creature standing in seat 7 stamps the
                // monster rule off its record although it is no monster.
                let ring_id = if actor.battle_monster_id.is_none() && !creature_seat {
                    legaia_engine_battle::battle_afterimage::party_ring_id(
                        actor.battle.current_anim,
                    )
                } else {
                    legaia_engine_battle::battle_afterimage::monster_ring_id(
                        clip_key,
                        player.solo_flag(),
                    )
                };
                let ghost_eligible =
                    legaia_engine_battle::battle_afterimage::ghost_eligible(ring_id);
                self.battle.ring_pushed.push(i);
                let frame_id = self.battle.frame_clock.frame_of(self.clock.display_frames);
                if self.battle.ring_push_frame.len() <= i {
                    self.battle.ring_push_frame.resize(i + 1, u64::MAX);
                }
                self.battle.ring_push_frame[i] = frame_id;
                actor.battle_pose_history.push_front(BattleGhostFrame {
                    pose: pose.clone(),
                    pos: [
                        i32::from(actor.move_state.world_x),
                        i32::from(actor.move_state.world_y),
                        i32::from(actor.move_state.world_z),
                    ],
                    ghost_eligible,
                    clip_key,
                    variant_track: player.variant_track(),
                    frame: after,
                    morphs: clip_morph_weights(
                        player,
                        actor.battle_clip_morphs.as_deref(),
                        player.cursor_sixteenths(),
                    ),
                    last_key: player.last_key(),
                    ring_cursor: player.ring_cursor(),
                });
                actor
                    .battle_pose_history
                    .truncate(BATTLE_POSE_HISTORY_SLOTS);
                actor.pose_frame = Some(pose);
                // The mesh-variant swap, run off the same node cursor right
                // after the facial animator at the end of the tick
                // (`FUN_80047430` `0x80048010..0x80048030`, frame argument
                // `(node[+0x68] << 16) >> 20`).
                step_model_table(
                    &mut actor.battle_model_table,
                    &mut actor.battle_drawn_objects,
                    player.variant_track(),
                    after,
                );
                // The loop-window rewind (`0x800477EC..0x80047878`) re-arms
                // the effect script only for a party seat playing the art
                // slot `0x11` whose latched id `+0x1DB` is `0x2B` or above
                // (`sltiu v0,s1,0x3` / `li v0,0x11` / `sltiu v0,v0,0x2b`,
                // then `sb zero,0x1f5` / `0x1f6` / `0x1f4`); any other clip
                // fires its effect records once per commit. Re-arming every
                // wrap re-spawned a looping cast clip's record every cycle:
                // `freed_summon_mid_cast` drew six or seven overlapping ray
                // bursts where retail holds one.
                //
                // A looping clip's *natural end* is a different path: retail
                // has no loop counter there and re-commits the still-queued
                // `+0x1DA` (`FUN_80047430` -> `FUN_8004AD80`), and every
                // commit zeroes the cursor (`sb zero,0x1f5` at `0x8004B060`),
                // so a walk re-fires its footfall records every cycle.
                let rearm_window = after < before
                    && i < 3
                    && actor.battle.current_anim == 0x11
                    && actor.battle.latched_anim >= 0x2B;
                let recommit = natural_end && player.is_looping() && !cut_first;
                // A loop's natural-end re-commit zeroes the cursor behind the
                // ending cycle's walks (below).
                if rearm_window {
                    actor.battle_effect_cursor = 0;
                }
                // The natural-end re-commit re-seeds the window
                // (`0x8004BDEC..0x8004BE0C` sits on every commit's path).
                if recommit {
                    // The commit zeroes the node cursor (`sh zero,0x68` at
                    // `0x8004B068`, on every path through `FUN_8004AD80`), so
                    // the advance's overshoot past the clip's end is dropped
                    // and the next cycle starts its next pass on keyframe 0.
                    // `tunnelc_freed_water_crystals_mid_cast`'s Vahn wraps his
                    // rate-7 idle from `138` to `0`; carried over, the engine's
                    // stood `10` ahead and its knockdown ran ahead with it.
                    // PORT: FUN_8004AD80 (`0x8004B068`, the cursor zero on the
                    // natural-end re-commit)
                    player.rewind();
                    player.reseed_loop_window();
                    if mirrors_loop {
                        actor.battle.hit_count_bound = player.entry_loop_count();
                    }
                }
                looped_recommit = recommit;
                walk_frame = Some(if natural_end {
                    player.walked_frame()
                } else {
                    after
                });
                Some(after)
            } else {
                None
            };
            // The same re-commit runs the rest of the commit's resets: the
            // per-clip hit index (`sb zero,0x1f4` at `0x8004B064`) and, for
            // the acting actor, the battle camera's ramp / accumulator /
            // latch (`0x8004BF50..0x8004BF78`). So an idle loop restarts
            // `ctx[+0x87C]` every cycle: `player_steal_skeleton_banner`'s
            // history ring holds Vahn's idle wrapping 22 vsyncs before the
            // save, and its accumulator reads `176` - eight a vsync from that
            // wrap, not from the idle's first commit 58 vsyncs back.
            // PORT: FUN_80047430 (`0x80047B54`, the natural-end commit of a
            // looping clip)
            // The crossing tick walks the ending cycle's effect script and cue
            // track on the advanced cursor, ahead of the re-commit that zeroes
            // `+0x1F5` / `+0x1F6` (the walks at `0x800478B8` / `0x800478E4`
            // run before the natural-end commit at `0x80047B54`): a record or
            // cue authored past a loop's last keyframe fires once a cycle, as
            // it ends. The hit walk keeps the new cycle's frame: its index is
            // zeroed already, and no loop's event frame stands past its count.
            // PORT: FUN_80047430 (`0x800478A8..0x800478E8` ahead of `0x80047B54`)
            if looped_recommit && let Some(f) = walk_frame {
                if walks.hits_and_effects {
                    self.step_actor_effect_script(i, f);
                }
                if walks.cues {
                    self.step_actor_anim_cues(i, f);
                }
            }
            // The end's displacement lands behind the ending clip's walks and
            // ahead of the commit (`0x80047A68..0x80047B2C`, past the walks at
            // `0x800478A0..0x800478E8`): a flinch's landing puff, authored on
            // its last frame, stands where the body was before the step
            // (`map03_death_trigger_strike`'s effect `7` at `(-62, 0, -81)`).
            if looped_recommit {
                self.step_natural_end(i, end_step.take());
            }
            if looped_recommit {
                // The commit's effect-cursor zero (`sb zero,0x1f5` at
                // `0x8004B060`), behind the ending cycle's walk.
                self.actors[i].battle_effect_cursor = 0;
                // The commit's rate decay runs on this path too
                // (`0x8004B080..0x8004B090`): a seat at any rate but `8` loops
                // at `4`, so a summon creature seated at `2` plays its idle at
                // twice the pace from its first wrap (capture: Aluru's arm 9).
                self.actors[i].battle.anim_rate =
                    legaia_engine_battle_vm::battle_anim_rate::commit_rate_decay(
                        self.actors[i].battle.anim_rate,
                    );
                self.actors[i].battle.input_cursor = 0;
                // The commit's cue-track cursor seed (`sb zero,0x1f6` at
                // `0x8004AFD0`, then the juggled re-hit's `1`): a walk's
                // second and later cycles re-fire their footfall cues. The
                // juggle byte is still the last pass's here, as at retail's
                // commit (`+0x1F7` is written after it, `0x80047E28`).
                let cue_cursor = self.battle_reaction_map(i).map_or(0, |map| {
                    let a = &self.actors[i];
                    let entry = self.battle_current_anim(i);
                    let first_cue = a
                        .battle_effect_script
                        .as_ref()
                        .and_then(|s| s.get(0x56..0x58))
                        .map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
                    legaia_engine_battle_loop::clip_ladder::recommit_cue_cursor(
                        map,
                        entry,
                        entry,
                        a.battle_juggle_window,
                        a.battle_monster_id.is_none(),
                        first_cue,
                    )
                });
                self.actors[i].battle_anim_cue_cursor = cue_cursor;
                // The natural end makes one commit (`jal 0x8004AD80` at
                // `0x80047B54`): when the byte below hands the loop over, that
                // commit is the staged clip's, and its tail (the camera reset,
                // the strike loop's reach snap) runs once, there. Run here as
                // well, the reach snap walked a locked walk's strike commit
                // twice: back off the arrival, then forward onto the edge
                // again, and Warman struck from `(138, 333)` where retail's
                // one walk back and the swing's root step leave `(136, 325)`.
                //
                // The end commits whatever byte `+0x1DA` holds, under any
                // stage bits (`0x80047B48..0x80047B58` tests none): a win
                // pose staged under bit 1 on the pass the idle ends goes in
                // there, not at the next cycle's gate frame.
                let hands_over =
                    self.actors[i].battle.queued_anim != self.actors[i].battle.current_anim;
                if !hands_over {
                    // The re-installed entry's solo byte (`0x8004BE18`), ahead
                    // of the camera reset: a looping clip that carries it dims
                    // the bystanders and draws the track coin at every wrap.
                    // PROT 0910's arm 7 stores the byte on Swordie's strike
                    // clip while it plays, so the clip's first commit draws
                    // nothing and the wrap in arm 10 draws one.
                    let solo = self.actors[i]
                        .battle_animation
                        .as_ref()
                        .map_or(0, |p| p.solo_flag());
                    self.commit_solo_handoff(solo);
                    self.note_active_clip_commit(i);
                }
                // A byte staged over the summon creature's loop waits here
                // ([`Self::summon_seat_waits_for_cycle`]).
                // So does a byte whose bit-0 cut the loop's `+0x76` lock
                // refused ([`Self::loop_cut_locked`]).
                // And the Spirit band's stage
                // ([`Self::bare_stage_waits_for_cycle`]).
                if hands_over {
                    self.commit_staged_battle_anim_at_boundary(i);
                    // This tick's pose is the old clip wrapped to frame 0, which
                    // retail's commit never decodes. A new clip shorter than the
                    // model takes its extra objects from the pose it keeps, so
                    // keep the one before the wrap (Ozma's shell halves stay
                    // folded on the shoulders through its 15-part clips).
                    let a = &mut self.actors[i];
                    if let Some(before) = a.battle_pose_history.get(1).map(|f| f.pose.clone()) {
                        a.pose_frame = Some(before);
                    }
                } else if commit_after {
                    // The re-commit zeroed the cursor ahead of the draw, so the
                    // draw's decode reads the loop's keyframe 0, not the
                    // advance's overshoot past the end: a step-3 idle wrapping
                    // from `136` decodes at `0`, where the advance's `148`
                    // blends a quarter toward keyframe 1. The body pair the
                    // next pass's range law and separation read is keyframe
                    // 0's: `noaru_barra_v2_strike`'s Vahn wraps on the pass
                    // Barra's swing lands, retail's decode reads the
                    // centroid `(-5, -60)` at cursor `0` (the port's blend
                    // read `(-5, -61)`), and that one unit tipped the
                    // separation pass's pair angle over `sin >> 10`'s step,
                    // pushing Vahn `(+3, -7)` and Barra `(-3, +7)` where
                    // retail's push is `(+1, -7)` / `(-1, +7)`.
                    // PORT: FUN_8004AD80 (`0x8004B068`, the cursor zero the draw decodes)
                    // REF: FUN_8004998C (the draw's decode at the zeroed cursor)
                    self.show_committed_first_keyframe(i);
                }
            }
            // `+0x1F7`, written for every node right after its cursor
            // advance (`0x80047E28..0x80047E54`).
            // PORT: FUN_80047430 (`0x80047E1C..0x80047E54`, the juggle window)
            let prev_juggle = self.actors[i].battle_juggle_window;
            self.actors[i].battle_juggle_window = Self::juggle_window_open(&self.actors[i]);
            // Per-frame effect-script walk for the committed record - the
            // engine seat of retail's `FUN_80047430` -> `FUN_801DEA50` call
            // pair (frame argument = the node's 12.4 anim cursor in whole
            // keyframes, which is `MonsterAnimPlayer::current_frame`).
            // Retail's walks run in the order hit, effect script, cue track
            // (`0x800478A0`, `0x800478B8`, `0x800478E4`). A blocked hit steps its
            // attacker's cue cursor over the impact cue (`0x801EE6EC`), so the
            // hit goes first where the slice has no commit to make ahead of it:
            // an impact cue on the hit's own keyframe would otherwise sound on a
            // block (Nova's clip 8).
            let hit_first =
                hits && frame.is_some() && !(commit_after && self.battle_commit_may_land(i));
            let commits = self.actors[i].battle_clip_commits;
            if hit_first {
                // The event cut commits behind the outgoing clip's effect and
                // cue walks, so the hit walk is handed their frame (a loop's
                // crossing has walked its ending cycle already).
                let outgoing = (!looped_recommit)
                    .then(|| walk_frame.or(frame))
                    .flatten()
                    .map(|f| (f, walks));
                self.walk_battle_node_hits(i, outgoing, &mut foreign);
            }
            // A hit walk that committed its own attacker's next clip made the
            // outgoing clip's walks ahead of the cut; the new clip's are the
            // post-commit re-walk's.
            let cut = self.actors[i].battle_clip_commits != commits;
            if let Some(frame) = frame.filter(|_| !cut) {
                // A loop's crossing walked its ending cycle above; this walk
                // is the new cycle's, retail's post-commit walk.
                // The post-commit walks read the node cursor the commit left
                // (`lhu a2,0x68(s5)` at `0x80047BE4` / `0x80047C28`, behind
                // the commit's `sh zero,0x68` at `0x8004B068`): keyframe 0,
                // not the advance's overshoot past the loop's end. A cue on
                // keyframe 1 of a loop whose wrap overshoots by a keyframe
                // (the Lippian Flute creature's walk, step `3` at rate `8`)
                // otherwise sounds on the wrap's pass, a pass early.
                // PORT: FUN_80047430 (`0x80047BC4..0x80047C38`, the walks on the committed cursor)
                let walk_frame = if looped_recommit {
                    self.actors[i]
                        .battle_animation
                        .as_ref()
                        .map_or(frame, |p| p.current_frame())
                } else {
                    walk_frame.unwrap_or(frame)
                };
                if walks.hits_and_effects {
                    self.step_actor_effect_script(i, walk_frame);
                }
                // ... and its third call, the animation cue track
                // (`FUN_800508DC`, same arguments).
                // REF: FUN_800508dc (the cue walk the crossing frame feeds)
                if walks.cues {
                    self.step_actor_anim_cues(i, walk_frame);
                }
            }
            self.step_natural_end(i, end_step.take());
            // A reaction a hit staged on this seat commits here, behind the
            // advance and the old clip's walks
            // (`World::commit_staged_battle_reaction`).
            if commit_after {
                self.commit_staged_battle_reaction(i, slice_natural_end, prev_juggle);
            }
            self.finish_battle_node_slice(i, commit_after, hits && !hit_first, &mut foreign);
            if slice_natural_end {
                self.absorb_natural_end_puff(i);
            }
            // A clip this seat's own slice committed behind its advance (the
            // natural end, the event cut, the staged commit) is what the
            // pass's draw decodes, on its first keyframe.
            if commit_after && self.actors[i].battle_clip_commits != commits_at_advance {
                self.show_committed_first_keyframe(i);
            }
        }
        // The cast tick's effect-child drive. On retail's cadence it runs
        // with the pass's draw instead (`World::tick_battle_anim_pass`).
        if !commit_after && only.is_none() {
            self.tick_battle_cast_drive(vsyncs);
        }
        if only.is_none() {
            self.latch_battle_node_colours();
        }
        self.actors
            .iter()
            .enumerate()
            .map(|(k, a)| {
                let moved = a
                    .battle_clip_commits
                    .wrapping_sub(start.get(k).copied().unwrap_or(a.battle_clip_commits));
                moved > foreign.get(k).copied().unwrap_or(0)
            })
            .collect()
    }

    /// The draw's decode of a body struck on this pass behind its own tick, by
    /// a later seat's slice or by the cast tick at the head of the draw: the
    /// decode reads the live `+0x1DA`, so a cursor past the clip's last keyframe
    /// leans into the reaction's first one, not the idle's. A retail RAM image
    /// of `garmel_zeto_pre_poisonous_bubbles`'s hit pass holds Vahn on clip
    /// `0`, cursor `132`, with `4` queued behind it.
    ///
    /// A summon creature's clip is staged the same way, by the arm that shows
    /// it: PROT 0922's arm 18 stores `+0x1DA` and `+0x1DC` at
    /// `0x801F801C..0x801F8020` behind the creature's tick, and the pass draws
    /// the last frame of clip `4` half-way into the first of clip `5`.
    // REF: FUN_8004998C (`0x80049A98..0x80049BD0`, the queue byte read at the decode)
    pub(in crate::world) fn lean_into_staged_reaction(&mut self, i: usize) {
        let creature = self.casting.summon_actor_slot == Some(i as u8);
        if self.actors[i].battle_reaction_stage.is_none() && !creature {
            return;
        }
        let Some(key) = self.actors[i]
            .battle_animation
            .as_ref()
            .and_then(|p| p.last_key())
        else {
            return;
        };
        let Some(target) = self.battle_tween_target(i) else {
            return;
        };
        if let Some(pose) = self.actors[i].pose_frame.as_mut() {
            for (out, bone) in pose.bone_outputs.iter_mut().zip(key.blend(&target)) {
                *out = bone;
            }
        }
    }

    /// The render half of the pass for each battle body's node colour word:
    /// the dispatcher `FUN_8001ADA4` calls the draw tick `FUN_800480D8` only
    /// for a node at view depth `0xA1` or deeper (`slti v0,v0,0xa1` at
    /// `0x8001AE9C` / `0x8001AEE8`), and only the draw tick runs the tint pass
    /// that writes `+0x74`. A body the camera leaves behind keeps the word it
    /// last drew with, so a monster a module hides there ticks on. Water
    /// Crystals' arm 2 hides Freed (`+0x04 = 0`, `+0x21C = 0xFF`) under a cut
    /// to the victim; a retail recording's watch on Freed's node holds its
    /// last `+0x74` store from arm 1 to arm 5's show, and its idle cursor
    /// walks on throughout, where the hide alone froze the engine's body.
    // PORT: FUN_8001ADA4 (`0x8001AE94..0x8001AEF4`, the near reject ahead of the draw tick)
    // REF: FUN_800480D8 (the draw tick whose tint pass writes `+0x74`)
    pub(in crate::world) fn latch_battle_node_colours(&mut self) {
        if self.mode != SceneMode::Battle {
            return;
        }
        let pose = (self.battle.camera.is_some() || self.battle.stage_camera.is_some())
            .then(|| self.battle_cam_pose());
        for i in 0..self.actors.len() {
            // A creature stood ahead of its seat arm's poll is no node yet:
            // no draw stores a word for it, and the installer's fresh node
            // takes its first advance whatever the arm hides.
            if self.summon_seat_behind_poll(i) {
                continue;
            }
            let drawn_deep = self
                .battle_actor_draw_plan(
                    i,
                    pose.as_ref(),
                    legaia_engine_camera::projection::BATTLE_WORLD_SCALE,
                    false,
                )
                .map(|p| p.view_z >= legaia_engine_battle_vm::battle_actor_tick::NEAR_REJECT_DEPTH);
            if drawn_deep == Some(true) {
                let zero = self.battle_node_colour_is_zero(i);
                self.actors[i].battle_node_colour_zero = Some(zero);
                if !zero && let Some(h) = self.battle.node_place_hold.get_mut(i) {
                    *h = None;
                }
            }
        }
    }

    /// The tail of actor `i`'s slice of the anim walk on retail's cadence:
    /// its staged commit, then (with `hits`) its hit walk and event-path
    /// commit. Retail makes every commit of a node inside that node's own
    /// tick, after its advance, and the actor list walks the nodes in seat
    /// order (`FUN_8002519C` calling each node's `+0x0C` handler
    /// `FUN_80047430`; `minigame_muscle_dome_retail_skeleton_hyper_arts`
    /// lists Vahn's node ahead of the Skeleton's). So a commit's
    /// battle-wide rate arm reaches a later seat in the same pass: Vahn's
    /// event-path cut into the SpecialStarter `0x1A` freezes every slot
    /// (`0x8004B728..0x8004B750`) before the Skeleton's advance that pass,
    /// and its reaction holds keyframe 3 (cursor `48`, the capture's
    /// history ring) where cutting after the whole walk let it reach
    /// keyframe 4. `foreign` counts, per seat, the commits a hit walk
    /// landed on a seat other than the walker.
    // PORT: FUN_80047430 (the per-node hit walk and commits after the advance)
    fn finish_battle_node_slice(
        &mut self,
        i: usize,
        commit_after: bool,
        hits: bool,
        foreign: &mut [u32],
    ) {
        if commit_after {
            let reaction_done = self.finish_reaction_at_natural_end(i);
            // A one-shot action clip whose cursor crossed its end on this pass
            // takes the natural end now as well, in the slice of the advance
            // that finished it: the tick commits behind the advance
            // (`0x80047A48..0x80047B58`; with `+0x1DC` bit 2 up it stages idle
            // first, `sb zero,0x1da` at `0x80047B44`), so the pass shows the
            // next entry's first keyframe. Left to the head of the next slice,
            // the body held the clip's last frame a pass longer:
            // `battle_jou_nighto_v3_eye_beam_mid_cast`'s Nighto stood on clip
            // `0x0A` at cursor `464` where retail's reads clip `0` at `0`.
            if !reaction_done && self.finish_staged_clip(i) {
                self.show_committed_first_keyframe(i);
            }
            self.commit_staged_battle_anim(i);
            if reaction_done && self.restore_idle_after_action_clip(i) {
                // The idle's commit is the natural end's (`jal 0x8004AD80` at
                // `0x80047B54`), so the pass draws its first keyframe. A
                // living body's last frame has tweened onto it already; one at
                // zero HP blends into nothing, and the monster that rose for
                // a Seru absorb would stand a pass on the get-up's last frame
                // past the step its end has just carried it.
                self.show_committed_first_keyframe(i);
            }
        }
        if hits {
            self.walk_battle_node_hits(i, None, foreign);
        }
        if let (Some(a), Some(c)) = (
            self.actors.get(i),
            self.battle.anim_slice_commits.get_mut(i),
        ) {
            *c = a.battle_clip_commits;
        }
        // The root-motion term this seat's tick steps: the entry it holds
        // once its own commits are made (`BattleState::anim_slice_roots`).
        if commit_after {
            if self.battle.anim_slice_roots.len() != self.actors.len() {
                self.battle.anim_slice_roots = vec![(None, 0); self.actors.len()];
            }
            let root = (
                self.battle_playing_root_motion(i),
                self.actors[i].battle.facing_angle,
            );
            self.battle.anim_slice_roots[i] = root;
        }
    }

    /// A reaction clip whose cursor crossed its end on this pass takes the
    /// natural-end path now, in the slice of the advance that finished it: the
    /// node tick commits after the advance (`0x80047A48..0x80047B58`), so the
    /// next entry stands on its first keyframe the pass the old clip ended, and
    /// state `0x20`'s reaction hold reads the idle on the pass after. The check
    /// at the head of the next slice held every reaction a pass longer on its
    /// last frame, and each strike's Done band with it.
    ///
    /// PORT: FUN_80047430 (`0x80047A48..0x80047B58`, the natural end)
    fn finish_reaction_at_natural_end(&mut self, i: usize) -> bool {
        let finished =
            self.actors
                .get(i)
                .and_then(|a| match (a.battle_reaction, &a.battle_animation) {
                    (Some(tag), Some(p)) if p.finished() => Some(tag),
                    _ => None,
                });
        let Some(tag) = finished else {
            return false;
        };
        self.finish_battle_reaction(i, tag);
        true
    }

    /// A staged one-shot whose player has finished takes its natural end:
    /// the same id staged again behind itself re-commits, a byte staged
    /// behind it commits, and otherwise the pair converges on idle and the
    /// idle loop resumes (defeat holds). Returns whether the seat's clip
    /// changed.
    fn finish_staged_clip(&mut self, i: usize) -> bool {
        let before = (
            self.actors[i].battle_clip_commits,
            self.actors[i].battle.current_anim,
            self.actors[i].battle_pose,
        );
        // Staged-clip end - the engine's anim-end signal (retail: the
        // anim system's completion edge). Clear `ADVANCE_DONE` so the
        // attack chain's read gate opens for the next strike byte, and
        // converge the id pair back to idle `0` when the SM hasn't
        // staged a new id meanwhile; the idle restore below then
        // resumes the loop.
        let staged_done = {
            let a = &self.actors[i];
            match (a.battle_staged_anim, &a.battle_animation) {
                (Some(id), Some(p)) if p.finished() => Some(id),
                _ => None,
            }
        };
        // The same id staged again behind itself - a monster stream that
        // repeats a byte (`[5, 5, 0]`) - reads as "nothing new" on the id
        // pair alone; the stage latch is what says a byte is waiting.
        // Retail's natural-end path calls `FUN_8004AD80` unconditionally
        // (`0x80047B30..0x80047B58`), and with `+0x1DA == +0x1D9` that is
        // the re-commit: the clip replays from its first keyframe with
        // its hit index zeroed. Converging to idle instead dropped the
        // second swing - and with it the parked-cursor hit that lands the
        // accumulated total on live HP, leaving the bar drained and the
        // SM parked in `0x51` for good.
        // PORT: FUN_80047430 (`0x80047B30..0x80047B58`, the natural-end commit)
        //
        // A capture caster's clip is the same case with no stage latch: the
        // module staged it once and left the byte, and the natural end
        // commits that byte again until the module stores another (Ultra
        // Charge's clip `7` wraps through the whole of arm 1).
        let restaged = staged_done.is_some_and(|id| {
            let b = &self.actors[i].battle;
            b.queued_anim == id
                && b.current_anim == id
                && (b
                    .flag_bits
                    .has(legaia_engine_battle_vm::battle_action::ActorFlags::ADVANCE_DONE)
                    || self.capture_caster_clip_loops(i, id))
        });
        if restaged {
            self.commit_staged_battle_anim_at_boundary(i);
        } else if let Some(id) = staged_done {
            let a = &mut self.actors[i];
            a.battle_staged_anim = None;
            a.battle
                .flag_bits
                .clear(legaia_engine_battle_vm::battle_action::ActorFlags::ADVANCE_DONE);
            if a.battle.queued_anim == id {
                a.battle.queued_anim = 0;
                a.battle.current_anim = 0;
            } else {
                // A byte was staged behind this clip (the retail one-ahead
                // stream): the natural-end commit installs it right here,
                // in the same tick, exactly as `FUN_8004AD80` is called
                // from the tick's natural-end path (`0x80047B54`). Leaving
                // it to the next frame's pair-inequality commit would let
                // the SM overwrite the queued byte first.
                self.commit_staged_battle_anim_at_boundary(i);
            }
        }
        // A finished one-shot action clip falls back to the idle loop -
        // except defeat, which holds its final (downed) keyframe.
        self.restore_idle_after_action_clip(i);
        let a = &self.actors[i];
        (a.battle_clip_commits, a.battle.current_anim, a.battle_pose) != before
    }

    /// A finished one-shot falls back to the idle loop, except defeat, which
    /// holds its final (downed) keyframe. Returns whether the idle went in.
    fn restore_idle_after_action_clip(&mut self, i: usize) -> bool {
        let restore = self.actors.get(i).is_some_and(|a| {
            a.battle_action_clips.is_some()
                && a.battle_reaction.is_none()
                && a.battle_pose != Some(legaia_engine_battle_vm::battle_action::Pose::Defeat as u8)
                && matches!(&a.battle_animation, Some(p) if p.finished())
        });
        if restore {
            self.apply_battle_pose(i, legaia_engine_battle_vm::battle_action::Pose::Idle as u8);
        }
        restore && matches!(&self.actors[i].battle_animation, Some(p) if !p.finished())
    }

    /// [`Self::commit_staged_battle_anim`] could install a clip on this seat now:
    /// a staged clip differs from the playing one and no one-shot holds it off.
    fn battle_commit_may_land(&self, i: usize) -> bool {
        self.actors.get(i).is_some_and(|a| {
            a.battle.queued_anim != a.battle.current_anim
                && !(a.battle_staged_anim.is_some()
                    && a.battle_animation
                        .as_ref()
                        .is_some_and(|p| !p.finished() && !p.is_looping()))
        })
    }

    /// One seat's hit walk inside its slice; a commit it made on another seat
    /// is that seat's foreign commit, not its own slice's.
    ///
    /// `outgoing` is the clip's own walk frame and gates where the slice has
    /// not made its effect and cue walks yet.
    fn walk_battle_node_hits(
        &mut self,
        i: usize,
        outgoing: Option<(i16, NodeWalkGates)>,
        foreign: &mut [u32],
    ) {
        // The seats ahead of the walker have made their tail copy this pass.
        // Into a kept buffer: this runs for every seat of every pass.
        let mut headings = std::mem::take(&mut self.battle_heading_scratch);
        headings.clear();
        headings.extend(
            self.actors[..i.min(self.actors.len())]
                .iter()
                .map(|a| a.battle.facing_angle),
        );
        let walked = self.tick_battle_hit_events_seat(i, outgoing);
        self.hold_turned_node_yaws(&headings);
        self.battle_heading_scratch = headings;
        if let Some(before) = walked {
            for (k, b) in before.into_iter().enumerate() {
                if k != i
                    && let (Some(a), Some(f)) = (self.actors.get(k), foreign.get_mut(k))
                {
                    *f += a.battle_clip_commits.wrapping_sub(b);
                }
            }
        }
    }

    /// Take the displacement a clip's natural end owes the body, once the
    /// ending clip's walks have read where it stood.
    // PORT: FUN_80047430 (`0x80047A68..0x80047B2C` behind the walks)
    fn step_natural_end(&mut self, i: usize, step: Option<(i16, i16)>) {
        if let (Some((dx, dz)), Some(a)) = (step, self.actors.get_mut(i)) {
            a.move_state.world_x = a.move_state.world_x.wrapping_add(dx);
            a.move_state.world_z = a.move_state.world_z.wrapping_add(dz);
        }
    }

    /// Keep the node's heading for every seat ahead of a hit walker that the
    /// walk turned: `headings` are those seats' headings before it
    /// ([`BattleState::node_yaw_hold`]).
    // PORT: FUN_80047430 (`0x80048084..0x800480A0`, the tail's trio copy a later seat's turn misses)
    pub(in crate::world) fn hold_turned_node_yaws(&mut self, headings: &[u16]) {
        if !self.toggles.battle_sm_frame_cadence {
            return;
        }
        for (k, &old) in headings.iter().enumerate() {
            if self.actors[k].battle.facing_angle == old {
                continue;
            }
            if self.battle.node_yaw_hold.len() != self.actors.len() {
                self.battle.node_yaw_hold = vec![None; self.actors.len()];
            }
            self.battle.node_yaw_hold[k].get_or_insert(old);
        }
    }

    /// The place and heading of every seat whose node tick is skipped
    /// ([`Self::battle_node_tick_skipped`]), for
    /// [`Self::hold_moved_black_nodes`] behind a cast module's seat writes.
    pub(in crate::world) fn black_node_roots(&self) -> Vec<(usize, [i16; 3], u16)> {
        if !self.toggles.battle_sm_frame_cadence {
            return Vec::new();
        }
        (0..self.actors.len().min(8))
            .filter(|&i| self.actors[i].active && self.battle_node_tick_skipped(i))
            .map(|i| {
                let a = &self.actors[i];
                let m = &a.move_state;
                (i, [m.world_x, m.world_y, m.world_z], a.battle.facing_angle)
            })
            .collect()
    }

    /// Leave the draw nodes of `before`'s seats where they stood. A cast
    /// module writes the live trios `+0x34` / `+0x44` alone, and the copy
    /// into the node is the seat's own tick, which a zero colour word skips:
    /// a victim that faded out under the cast stays where the module stood it
    /// when the module puts its seat back. RAM behind Barra's arm `0xF` holds
    /// a felled Zeto's node at `(0, 0, -170)`, yaw `0`, for the rest of the
    /// battle, his seat at `(-548, 0, 249)`, yaw `2260`.
    // PORT: FUN_80047430 (`0x800474D4..0x800474E0` over `0x80048064..0x800480A0`, the trio copies a black seat misses)
    pub(in crate::world) fn hold_moved_black_nodes(&mut self, before: &[(usize, [i16; 3], u16)]) {
        let n = self.actors.len();
        for &(i, place, yaw) in before {
            let a = &self.actors[i];
            let m = &a.move_state;
            if [m.world_x, m.world_y, m.world_z] != place {
                self.battle.node_place_hold.resize(n, None);
                self.battle.node_place_hold[i].get_or_insert(place);
            }
            if self.actors[i].battle.facing_angle != yaw {
                self.battle.node_yaw_hold.resize(n, None);
                self.battle.node_yaw_hold[i].get_or_insert(yaw);
            }
        }
    }

    /// The place seat `slot`'s body draws at: its node's copy
    /// ([`BattleState::node_place_hold`]), else the seat's own. A lit body
    /// draws at its seat whatever its node held: the after-image walk ahead
    /// of the draw ends on the seat's trio (`0x80049570..0x8004958C`). RAM
    /// at Palma's arm 14 exit has the target's node moved with its seat on
    /// the pass its colour comes back, the clip cursor still.
    // REF: FUN_80049348
    pub fn battle_node_place(&self, slot: usize) -> Option<[i16; 3]> {
        let m = &self.actors.get(slot)?.move_state;
        Some(
            self.battle
                .node_place_hold
                .get(slot)
                .copied()
                .flatten()
                .filter(|_| self.battle_node_colour_is_zero(slot))
                .unwrap_or([m.world_x, m.world_y, m.world_z]),
        )
    }

    /// The heading seat `slot`'s body draws under: its node's copy
    /// ([`BattleState::node_yaw_hold`]), else the seat's own.
    pub fn battle_node_yaw(&self, slot: usize) -> Option<u16> {
        let a = self.actors.get(slot)?;
        Some(
            self.battle
                .node_yaw_hold
                .get(slot)
                .copied()
                .flatten()
                .unwrap_or(a.battle.facing_angle),
        )
    }

    /// The cast tick's effect-child drive (`FUN_801E09F8`, after its census):
    /// the move-FX streak's counter walk and the homing slots, once per
    /// vsync of `vsyncs`. The cast tick is the draw's (`jal 0x801E09F8` in
    /// the battle draw tick `FUN_800480D8`), so on retail's cadence it runs
    /// at the tail of the anim pass (`World::tick_battle_anim_pass`); per
    /// vsync it stays at the anim tick's tail too.
    pub(in crate::world) fn tick_battle_cast_drive(&mut self, vsyncs: u8) {
        // On retail's cadence the drive is one call a battle frame with the
        // frame step folded into every counter and step
        // (`HomingSlots::step_pass`), not `step` one-vsync calls: the
        // counters fall `4 * step` and are tested once, so a re-armed list
        // spawn or a landing waits for the next pass.
        if self.toggles.battle_sm_frame_cadence {
            if vsyncs > 0 {
                let streak_before = self.casting.move_fx_streak.counter_word;
                self.casting.move_fx_streak.tick_counter_by(vsyncs);
                self.deal_move_fx_streak(streak_before);
                self.tick_homing_slots_pass(vsyncs, streak_before);
            }
            return;
        }
        for _ in 0..vsyncs {
            // The move-FX streak counter walk (retail `FUN_801E09F8` phase
            // 1): `ctx[+0x6C6]` falls 4 per frame, shrinking the trail's
            // half-width and scheduling the afterimage -> ribbon emitter
            // handoff.
            let streak_before = self.casting.move_fx_streak.counter_word;
            self.casting.move_fx_streak.tick_counter();
            self.deal_move_fx_streak(streak_before);
            self.tick_homing_slots();
        }
    }

    /// The track coin a capture's strike deal holds for a commit now
    /// (`BattleState::capture_track_coin`): the value retail's recording
    /// stood on [`DEALT_COIN_LOOKAHEAD`] display frames on, so a commit a
    /// few frames ahead of retail's still reads retail's draw. `None` outside
    /// that oracle; the draw on the world stream stands.
    fn dealt_track_coin(&self) -> Option<u8> {
        let at = self.clock.display_frames + DEALT_COIN_LOOKAHEAD;
        self.battle
            .capture_track_coin
            .iter()
            .take_while(|&&(f, _)| f <= at)
            .last()
            .map(|&(_, c)| c)
    }

    pub fn commit_staged_battle_anims(&mut self) {
        for i in 0..self.actors.len() {
            self.commit_staged_battle_anim(i);
        }
    }

    /// Single-actor arm of [`Self::commit_staged_battle_anims`]. Public so
    /// tests can drive one slot deterministically.
    ///
    /// Retail commits only at a **clip boundary**: `FUN_8004AD80` is called
    /// from the anim tick's natural-end path and its bit-1 event-path cut
    /// (and directly on a bit-0 "commit now"), never merely because
    /// `+0x1DA != +0x1D9`. So while a staged one-shot clip is still in
    /// flight, a byte staged behind it waits here - the natural end
    /// ([`Self::tick_battle_animations`]) or the event cut
    /// (`World::tick_battle_hit_events`) then calls
    /// [`Self::commit_staged_battle_anim_at_boundary`]. A looping player
    /// (the walk) is exempt: retail replays it by re-committing at every
    /// cycle end, and the engine's player has no cycle edge to hand over
    /// on, so a byte staged over the walk commits at once (the pre-boundary
    /// pacing).
    pub fn commit_staged_battle_anim(&mut self, i: usize) {
        let Some(actor) = self.actors.get(i) else {
            return;
        };
        // A byte equal to the playing clip is a re-commit, not a no-op, once
        // a cut bit stands over it: the tick's bit-0 / bit-1 paths call the
        // commit `FUN_8004AD80` with no compare of `+0x1DA` against `+0x1D9`
        // (`0x800478EC..0x80047A40`), and the commit re-installs the entry at
        // cursor `0` (`0x8004B064..0x8004B068`) with its rate decay and
        // cursor zeroes. Only with neither bit does an equal byte wait - for
        // the clip's natural end, which re-commits it too.
        // PORT: FUN_80047430 (`0x800478EC..0x80047A40`, the cut calls no compare)
        let cut_bits = actor
            .battle
            .flag_bits
            .has(legaia_engine_battle_vm::battle_action::ActorFlags::WINDUP_DONE)
            || actor
                .battle
                .flag_bits
                .has(legaia_engine_battle_vm::battle_action::ActorFlags::ADVANCE_DONE);
        if actor.battle.queued_anim == actor.battle.current_anim && !cut_bits {
            return;
        }
        let in_flight = actor.battle_staged_anim.is_some()
            && actor
                .battle_animation
                .as_ref()
                .is_some_and(|p| !p.finished() && !p.is_looping());
        if in_flight {
            if let Some(p) = actor.battle_animation.as_ref() {
                log::trace!(
                    "battle anim: slot {i} staged {:#04x} waits for the boundary of {:?} (frame {} / {}, loop cycles left {})",
                    actor.battle.queued_anim,
                    actor.battle_staged_anim,
                    p.current_frame(),
                    p.frame_count(),
                    p.loop_cycles_remaining()
                );
            }
            return;
        }
        // A looping clip (the idle, the walk) is cut mid-cycle by the same
        // two tick paths as a one-shot (`0x800478EC..0x80047948`): `+0x1DC`
        // bit 0 commits at once, bit 1 only once the cursor frame is past the
        // entry's gate frame by more than two frames, and both refuse an
        // entry carrying the `+0x76` lock. The strike loop stages each byte
        // under bit 1 (`0x801E3758`) over the idle that `0x19`'s arrival
        // committed under bit 0 (`0x801E35C0`), so the first swing waits for
        // idle frame 3 - `player_steal_skeleton_pre` holds Vahn on idle at
        // cursor `0x20` with `0x0F` staged under bit 1. A byte staged under
        // neither bit waits for the cycle's natural end in retail; the
        // engine's looping player has no cycle edge to hand over on, so that
        // case keeps committing at once.
        // PORT: FUN_80047430 (`0x800478EC..0x80047948`, the looping-clip half)
        let bits = actor.battle.flag_bits;
        // A creature byte staged with the `+0x1DC` bump (PROT 0907's arm 8,
        // `0x801F7A44..0x801F7A5C`) takes bit 0, which cuts the playing clip
        // at once (`0x800478F4`) - unless that clip's entry carries the
        // `+0x76` lock (`0x80047940..0x80047948`), which leaves the byte to
        // the natural end like a bare `+0x1DA` store.
        let cut_now = bits.has(legaia_engine_battle_vm::battle_action::ActorFlags::WINDUP_DONE)
            && actor
                .battle_animation
                .as_ref()
                .and_then(|p| p.hit_source())
                .is_none_or(|s| s.event_lock == 0);
        if (self.summon_seat_waits_for_cycle(i)
            || self.loop_cut_locked(i)
            || self.bare_stage_waits_for_cycle(i))
            && !cut_now
            && actor
                .battle_animation
                .as_ref()
                .is_some_and(|p| p.is_looping())
        {
            return;
        }
        if !bits.has(legaia_engine_battle_vm::battle_action::ActorFlags::WINDUP_DONE)
            && bits.has(legaia_engine_battle_vm::battle_action::ActorFlags::ADVANCE_DONE)
            && let Some(p) = actor.battle_animation.as_ref()
            && p.is_looping()
        {
            let (frames, lock) = p
                .hit_source()
                .map_or(([0; 4], 0), |s| (s.event_frames, s.event_lock));
            if !legaia_engine_battle_vm::battle_action::event_commit_due(
                &frames,
                Self::committed_four_slot_beat(actor),
                lock,
                p.current_frame(),
            ) {
                return;
            }
        }
        self.commit_staged_battle_anim_at_boundary(i);
    }

    /// Whether actor `i`'s byte is staged under the `+0x1DC` bit-0 "commit
    /// now" over a looping clip whose entry carries the `+0x76` lock: the
    /// tick's cut refuses it (`lbu v0,0x76(s3); bne v0,zero,0x80047a48` at
    /// `0x80047940..0x80047948`), so the byte waits for the loop's natural
    /// end (`0x80047B54`). The approach poll's arrival stages idle under bit
    /// 0 (`0x801E35BC..0x801E35C8`); over a locked walk, retail plays the
    /// walk on into the strike loop (`battle_retona_king_frog_strike` reads
    /// `0x1E` on clip `1` with the accumulator `168` into its cycle).
    pub(in crate::world) fn loop_cut_locked(&self, i: usize) -> bool {
        let Some(a) = self.actors.get(i) else {
            return false;
        };
        a.battle
            .flag_bits
            .has(legaia_engine_battle_vm::battle_action::ActorFlags::WINDUP_DONE)
            && a.battle_animation.as_ref().is_some_and(|p| {
                p.is_looping() && p.hit_source().is_some_and(|s| s.event_lock != 0)
            })
    }

    /// The commit body, run at a clip boundary (see
    /// [`Self::commit_staged_battle_anim`]). With the staged byte equal to
    /// the committed id this is retail's **re-commit** of a still-queued
    /// clip: the same entry is re-installed with its cursor and hit index
    /// zeroed (`0x8004B064..0x8004B068`) - the port rewinds the in-flight
    /// player in place. Either way the stage latch `+0x1DC` bit 1
    /// (`ADVANCE_DONE`) clears, which is what lets the strike loop read its
    /// next byte.
    /// Whether actor `i`'s `+0x21B` follows its clip's loop counter: the
    /// summon creature's, which the cast modules read (PROT 0904's arm 7,
    /// PROT 0907's arm 10). The same byte on the other seats carries
    /// readers of its own (the magic hit loop's bound, the battle camera's
    /// arm selector) that the port still feeds separately, so the mirror
    /// stays on the creature.
    pub(in crate::world) fn mirrors_loop_counter(&self, i: usize) -> bool {
        self.casting.summon_actor_slot == Some(i as u8)
    }

    /// Retail's acting slot `ctx[+0x13]` as the port holds it. Through the
    /// end-of-battle sequence it is the pose actor - the one field the
    /// sequencer's framing, the camera-ghost pass and the commit's camera
    /// reset all read. On a win that is the seat the action SM's victory arm
    /// left in `battle_ctx.active_actor` (the member who finished the fight);
    /// a party wipe keeps whoever acted last, usually the monster that landed
    /// the wiping blow. An escape skips the framing (`0x8004E720`) and keeps
    /// the mirror.
    pub(in crate::world) fn retail_acting_slot(&self) -> u8 {
        match self.battle.victory {
            Some(seq)
                if seq.cause != legaia_engine_battle_vm::battle_action::BattleEndCause::Escaped =>
            {
                seq.pose_actor as u8
            }
            _ => self.battle_ctx.active_actor,
        }
    }

    /// The commit's battle-camera reset: when the committing actor is the
    /// active one (`lbu v0,0x13(v1); bne s3,v0` then `sb zero,0x26e` /
    /// `sw zero,0x87c` / `sb zero,0x26f` at `0x8004BF50..0x8004BF78`), the
    /// framings that read the ramp / accumulator / latch run from this
    /// clip's own start. The port bumps a counter the camera watches.
    // REF: FUN_8004AD80
    pub(in crate::world) fn note_active_clip_commit(&mut self, i: usize) {
        if i == usize::from(self.retail_acting_slot()) {
            self.battle_ctx.active_clip_commits =
                self.battle_ctx.active_clip_commits.wrapping_add(1);
            self.battle_ctx.active_clip_commit_frame = self.clock.display_frames;
        }
        // The commit's tail: a strike clip the acting actor commits in the
        // strike loop stands it on the edge of its reach.
        // REF: FUN_8004AD80 (`0x8004BF7C..0x8004C118`)
        if i == usize::from(self.battle_ctx.active_actor)
            && self.battle_ctx.action_state
                == legaia_engine_battle_vm::battle_action::ActionState::AttackChain.as_byte()
        {
            self.commit_reach_snap(i);
        }
    }

    /// The entry's solo / freeze byte `+0x87` handed to `FUN_8004E13C`
    /// (`0x8004BE18..0x8004BE2C`): every commit reaches it once the entry is
    /// installed at `0x8004BDD8` - an install, a re-commit of the playing
    /// entry and the idle commit alike - so a clip that carries the byte
    /// dims the bystanders, sets `ctx[+0x243]` and draws the track coin
    /// (`rand()`) each time it commits, its re-commits at a natural end
    /// included. `0` hands nothing over.
    // PORT: FUN_8004AD80 (`0x8004BE18..0x8004BE2C`, the solo byte's hand-off on every commit path)
    pub(in crate::world) fn commit_solo_handoff(&mut self, v: u8) {
        if v == 0 {
            return;
        }
        self.sweep_solo_bystanders();
        self.casting.module_solo_commit = true;
        if v == 2
            && self.battle_ctx.gauge_rearm_latch != 2
            && self.battle_ctx.active_actor < self.party.party_count
        {
            let drawn = (self.next_rand() & 1) as u8;
            // A capture's strike deal hands out retail's coin for the
            // draw (`BattleState::capture_yaw_coin`); the word is drawn
            // either way.
            let coin = self.battle.capture_yaw_coin.pop_front().unwrap_or(drawn);
            self.battle_ctx.swing_yaw_seeds = self.battle_ctx.swing_yaw_seeds.wrapping_add(1);
            self.battle_ctx.swing_yaw_coin = coin;
            self.battle_ctx.camera_variant = 0;
        }
        self.battle_ctx.gauge_rearm_latch = v;
        // The routine's tail: `ctx[+0x26D] = rand() % 2`
        // (`0x8004E2BC..0x8004E2DC`), on every such commit, after the
        // re-seed's own draw.
        self.battle_ctx.track_coin = (self.next_rand() & 1) as u8;
        if let Some(coin) = self.dealt_track_coin() {
            self.battle_ctx.track_coin = coin;
        }
    }

    /// The commit's idle re-raise of the defeat fade
    /// (`0x8004B6A4..0x8004B6DC`): a commit whose staged id is the idle `0`
    /// (`lbu 0x1da` / `bne`), on a seat at HP `0` (`lhu 0x14c` / `bne`), while
    /// a Seru absorb is staged (`ctx[+0x269]`), stores `+0x21C = 2`. Every
    /// commit reaches it - past the monster death arm and around it, party
    /// seats and monsters alike - so a body that rose for the absorb and
    /// returns to idle at zero HP is put back into the fade, whatever any
    /// pass wrote over `+0x21C` while it stood. Retail stores the byte
    /// alone; the engine's resting colour word `0` stands for neutral, so a
    /// body entering the fade here starts it from neutral, as the death arm's
    /// entry does ([`Self::enter_defeat_fade`]).
    // PORT: FUN_8004AD80 (`0x8004B6A4..0x8004B6DC`, the idle commit's fade re-raise)
    pub(in crate::world) fn raise_absorb_idle_fade(&mut self, i: usize, staged: u8) {
        let seru = self.battle_ctx.absorbed_seru != 0;
        if let Some(a) = self.actors.get_mut(i)
            && staged == 0
            && a.battle.hp == 0
            && seru
        {
            Self::enter_defeat_fade(a);
        }
    }

    /// `+0x21C = 2`, the defeat fade, in the engine's colour convention: the
    /// resting colour word `0` stands for neutral, so a body entering the
    /// fade starts it from the neutral word - on **entry** only. A body
    /// already fading keeps its word, which may have walked to black
    /// (`0`): re-stamping it there would restart the fade.
    pub(in crate::world) fn enter_defeat_fade(a: &mut Actor) {
        use legaia_engine_battle_vm::battle_formulas::{STATE_DEFEAT_FADE, TINT_NEUTRAL};
        if a.battle.render_flag != STATE_DEFEAT_FADE && a.battle.render_color == 0 {
            a.battle.render_color = TINT_NEUTRAL;
        }
        a.battle.render_flag = STATE_DEFEAT_FADE;
    }

    // PORT: FUN_8004AD80 (the commit body; boundary selection is the tick's)
    pub(in crate::world) fn commit_staged_battle_anim_at_boundary(&mut self, i: usize) {
        use legaia_engine_battle_vm::battle_action::ActorFlags;
        use vm::anim_vm::{StagedAnimTarget, resolve_staged_anim};
        let Some(actor) = self.actors.get_mut(i) else {
            return;
        };
        let q = actor.battle.queued_anim;
        // The commit prologue's Arts-banner cancel (`0x8004ADBC..0x8004ADE8`,
        // ahead of every other write in the routine, idle re-commit included):
        // a banner in flight whose own actor commits again moves into the
        // `5..=8` retire band and restarts its clock.
        // REF: FUN_8004AD80
        if let Some((stage, level)) =
            legaia_engine_battle_vm::battle_action::banner_cancel_on_commit(
                self.battle_ctx.arts_banner_stage,
                i as u8,
                self.battle_ctx.active_actor,
            )
        {
            self.battle_ctx.arts_banner_stage = stage;
            self.battle_ctx.arts_banner_level = level;
        }
        // The sustained-cue teardown, against the latch both clip channels
        // share ([`Self::commit_sustained_teardown`]).
        self.commit_sustained_teardown(i, q);
        // The art-name label's close (`0x8004AE70..0x8004AEAC`): a party seat
        // (`sltiu v0,s3,0x3`) whose outgoing clip sits on dynamic slot
        // `0x11` - every art constant and the SpecialStarter install there -
        // under an attack command (`+0x1DE == 3`), and whose latched id
        // `+0x1DB` is not the SpecialStarter `0x1A`, destroys widget `0x21`,
        // the label. Ahead of the latch below and of the re-commit return,
        // as in retail. The art-constant arm re-opens it on this same commit
        // when the incoming id names another art.
        // REF: FUN_8004AD80
        {
            let b = &self.actors[i].battle;
            if self.actors[i].battle_monster_id.is_none()
                && b.current_anim == vm::anim_vm::DYNAMIC_ART_SLOT_B
                && b.action_category
                    == legaia_engine_battle_vm::battle_action::ActionCategory::Attack.as_byte()
                && b.latched_anim != 0x1A
            {
                self.battle.move_label_closed = true;
            }
        }
        // The monster move-name label (`0x8004AEBC..0x8004AF88`), also ahead
        // of the re-commit return: a monster seat's outgoing clip whose entry
        // `+0x77` is non-zero destroys widget `0x21`, and an incoming clip
        // whose `+0x77` is non-zero opens element `0x4C` on that spell id's
        // name. Every commit runs it, the hand-off to idle included.
        // REF: FUN_8004AD80
        if self.actors[i].battle_monster_id.is_some() {
            let key = |clip: u8| {
                self.actors[i]
                    .battle_action_clips
                    .as_ref()
                    .and_then(|cl| cl.get(clip as usize))
                    .and_then(|c| c.as_ref())
                    .map_or(0, |c| c.attach_key)
            };
            let outgoing = key(self.actors[i].battle.current_anim);
            let incoming = key(q);
            if outgoing != 0 {
                self.battle.monster_move_label = None;
                self.battle.cast_label_commit = Some(None);
            }
            if incoming != 0 {
                self.battle.monster_move_label = Some(incoming);
                self.battle.cast_label_commit = Some(Some(incoming));
            }
        }
        // The idle commit's fade re-raise (`0x8004B6A4..0x8004B6DC`), on the
        // re-commit as on the install.
        self.raise_absorb_idle_fade(i, q);
        let mirrors_loop = self.mirrors_loop_counter(i);
        let actor = &mut self.actors[i];
        if q == actor.battle.current_anim {
            // A re-commit passes the rate decay as well (`0x8004B080`, ahead of
            // the install arms).
            actor.battle.anim_rate = legaia_engine_battle_vm::battle_anim_rate::commit_rate_decay(
                actor.battle.anim_rate,
            );
            if let Some(p) = actor.battle_animation.as_mut() {
                p.rewind();
                // The seed (`0x8004BDEC..0x8004BE0C`) runs on a re-commit too.
                p.reseed_loop_window();
                if mirrors_loop {
                    actor.battle.hit_count_bound = p.entry_loop_count();
                }
            }
            actor.battle_effect_cursor = 0;
            actor.battle_anim_cue_cursor = 0;
            actor.battle.input_cursor = 0;
            actor.battle_clip_commits = actor.battle_clip_commits.wrapping_add(1);
            actor
                .battle
                .flag_bits
                .clear(ActorFlags::ADVANCE_DONE | ActorFlags::WINDUP_DONE);
            // `+0x1DB = +0x1DA` (`0x8004AEB0..0x8004AEB8`) sits ahead of the
            // re-commit as of the install: an art re-committing on its
            // dynamic slot latches the slot number, not the art id.
            let solo = actor.battle_animation.as_ref().map_or(0, |p| p.solo_flag());
            let latch = self.expansion_art_latch(i, q);
            self.actors[i].battle.latched_anim = latch;
            // The re-installed entry's solo byte (`0x8004BE18`).
            self.commit_solo_handoff(solo);
            // The re-commit runs the same tail as an install, the camera
            // reset included (`0x8004BF50..0x8004BF78`).
            self.note_active_clip_commit(i);
            return;
        }
        // The install path re-zeroes the battle camera's ramp / accumulator /
        // latch when the committing actor is the active one
        // (`lbu v0,0x13(v1); bne s3,v0` then `sb zero,0x26e` / `sw zero,0x87c`
        // / `sb zero,0x26f` at `0x8004BF50..0x8004BF78`), so every framing
        // that reads them - the summon close-up's swing, the per-art arms -
        // runs from the clip's own start rather than from the action's.
        // REF: FUN_8004AD80
        self.note_active_clip_commit(i);
        if i == usize::from(self.retail_acting_slot()) {
            self.battle_ctx.active_clip_installs =
                self.battle_ctx.active_clip_installs.wrapping_add(1);
        }
        // `+0x1DB = +0x1DA` (`FUN_8004AD80` `0x8004AEB0..0x8004AEB8`), taken
        // BEFORE the art-bank rewrite below turns an id >= 0x10 into its
        // dynamic slot number - so the latch keeps the RAW staged id, which
        // is the id space both battle-camera dispatch tables index.
        // An expansion pack art's clip latches the retail constant it
        // borrows (identity for every retail byte and with no pack).
        let latch = self.expansion_art_latch(i, q);
        self.actors[i].battle.latched_anim = latch;
        // The arts slow-motion arms (`FUN_8004AD80`; kernel
        // `legaia_engine_battle_vm::battle_anim_rate`). Order is retail's: the
        // unconditional decay first (`0x8004B080` - a non-normal actor's
        // committing clip rises to half speed), then the staged-id arms.
        // The SpecialStarter (`0x1A`) freezes every slot and puts the
        // acting actor at quarter speed; an art constant (`>= 0x1B`) drops
        // the whole battle to half speed (quarter under an armed
        // `ctx[+0x243]`). The restore back to normal is the SM's Done arm
        // (`FUN_801E93C8` via `battle_gauge_rearm::restore_anim_rates`).
        {
            use legaia_engine_battle_vm::battle_anim_rate as rl;
            let decayed = rl::commit_rate_decay(self.actors[i].battle.anim_rate);
            self.actors[i].battle.anim_rate = decayed;
            let marker = self.battle_ctx.gauge_rearm_latch != 0;
            // Party-ness is the actor's identity, not its slot: the engine
            // seats monsters wherever the formation put them (retail's
            // 0..2 / 3..7 split is `battle_monster_id` here).
            let is_party = self.actors[i].battle_monster_id.is_none();
            match rl::staged_commit_rate_effect(q, is_party, marker) {
                rl::CommitRateEffect::StarterFreeze => {
                    // Both arms walk retail's seven table seats
                    // (`sltiu v0,s2,0x7` at `0x8004B740`, the `+0x1C` bound
                    // at `0x8004BB74`): a fifth monster, at seat `7`, keeps
                    // its rate, as the restore `FUN_801E93C8` leaves it.
                    for e in self.battle_table_seats() {
                        self.actors[e].battle.anim_rate = rl::AnimRate(rl::RATE_FROZEN);
                    }
                    self.actors[i].battle.anim_rate = rl::AnimRate(rl::RATE_QUARTER);
                    // The same arm raises the Arts announcement banner. Retail
                    // reaches it only for a party seat, which is the engine's
                    // `battle_monster_id == None` (`is_party` above), and the
                    // rate arm has already established both that and the
                    // staged id. The middle pick is the queue-builder's own
                    // side array `0x801F6990[ctx[+0x15] - 1]`, which the
                    // engine models per actor as `starter_marks` - so the
                    // banner the player sees comes off the very marks the
                    // build loop and the Super tail-replace left behind.
                    // REF: FUN_8004AD80 (`0x8004B754..0x8004BB44`)
                    if is_party {
                        let seat = self
                            .battle_ctx
                            .arts_banner_seat_flags
                            .get(i)
                            .copied()
                            .unwrap_or(0)
                            != 0;
                        let b = &self.actors[i].battle;
                        let pick = usize::from(b.strike_index)
                            .checked_sub(1)
                            .and_then(|k| b.starter_marks.and_then(|m| m.get(k).copied()))
                            .map(|w| w as u8);
                        let found_stage = self.battle_ctx.arts_banner_stage;
                        let (stage, level) =
                            legaia_engine_battle_vm::battle_action::banner_on_starter_commit(
                                seat, pick,
                            );
                        self.battle_ctx.arts_banner_stage = stage;
                        self.battle_ctx.arts_banner_level = level;
                        // The same block's voice: the Miracle seat's / the
                        // starter mark's generic line, else the Hyper Art
                        // fanfare (`0x8004B7D0` / `0x8004BB34`).
                        self.emit_starter_commit_voice(i, found_stage);
                    }
                }
                rl::CommitRateEffect::StrikeSlow { rate } => {
                    for e in self.battle_table_seats() {
                        self.actors[e].battle.anim_rate = rl::AnimRate(rate);
                    }
                }
                rl::CommitRateEffect::None => {}
            }
        }
        // Every commit zeroes the per-clip hit index (`sb zero,0x1f4` at
        // `0x8004B064`) and releases the stage latches (bits 0 and 1 of
        // `+0x1DC`, the `andi 0xFC` / `0xF8` at the two commit paths): the
        // strike loop may now read the byte behind this one. Idle included.
        {
            let a = &mut self.actors[i];
            a.battle.input_cursor = 0;
            a.battle
                .flag_bits
                .clear(ActorFlags::ADVANCE_DONE | ActorFlags::WINDUP_DONE);
        }
        let actor = &self.actors[i];
        // Staged idle: converge and resume the loop. A staged clip in
        // flight is dropped (retail: the commit replaces the playing
        // record unconditionally).
        if q == 0 {
            let idle = legaia_engine_battle_vm::battle_action::Pose::Idle as u8;
            let a = &mut self.actors[i];
            a.battle.current_anim = 0;
            a.battle_staged_anim = None;
            // Counted like any other install, so an idle the SM's pass
            // committed ahead of the seat's slice skips that slice's advance
            // ([`Self::tick_battle_animations_walk_of`]'s `fresh_from_hit`):
            // in retail the module's bump only stages `+0x1DA = 0`, the
            // node tick advances the outgoing clip and then commits, zeroing
            // the cursor (`sh zero,0x68` at `0x8004B068`), so the idle starts
            // the next pass on keyframe 0. `nivora_duel_pre_megaton_press`:
            // PROT 0959's arm `0x0F` stages Che's idle with the bump
            // (`0x801F7FDC`) and the recording holds clip `0` at cursor `0`
            // for the pass that enters arm `0x10`; uncounted, the engine's
            // stood one step (`12`) ahead through the rest of the cast.
            // PORT: FUN_80047430 (`0x800478EC..0x80047A44`, the commit behind the advance)
            a.battle_clip_commits = a.battle_clip_commits.wrapping_add(1);
            let was_idle = a.battle_pose == Some(idle);
            self.apply_battle_pose(i, idle);
            // The idle install is a commit like any other: `FUN_8004AD80`
            // zeroes the node cursor on every path (`sh zero,0x68` at
            // `0x8004B068`) and the draw's decoder `FUN_8004998C` reads the
            // new entry there, so the pass that commits the idle draws its
            // keyframe 0, not the outgoing clip's pose the slice's advance
            // decoded. `battle_jou_party_noa_dragon_fangs_super_open`'s Noa:
            // the arrival's bit-0 cut (`0x801E35BC..0x801E35C8`) commits the
            // idle behind the walk's advance, and her ring holds clip `0` at
            // cursor `0` on that pass over the walk's `96`.
            // PORT: FUN_8004AD80 (`0x8004B068`, the idle install's cursor zero)
            // REF: FUN_8004998C (the draw's decode at the zeroed cursor)
            if self.toggles.battle_sm_frame_cadence
                && self.toggles.battle_idle_commit_first_keyframe
                && !was_idle
                && self.actors[i].battle_pose == Some(idle)
            {
                self.show_committed_first_keyframe(i);
            }
            if mirrors_loop && let Some(a) = self.actors.get_mut(i) {
                a.battle.hit_count_bound = a
                    .battle_animation
                    .as_ref()
                    .map_or(0, |p| p.entry_loop_count());
            }
            // The idle entry's solo byte (`0x8004BE18`).
            let solo = self.actors[i]
                .battle_action_clips
                .as_ref()
                .and_then(|cl| cl.first())
                .and_then(|c| c.as_ref())
                .and_then(|c| c.entry_solo_flag())
                .unwrap_or(0);
            self.commit_solo_handoff(solo);
            return;
        }
        // The art-constant arm (`staged >= 0x1B`, `0x8004BB5C..0x8004BC40`)
        // places and opens the name label (`FUN_8004C650`, then
        // `FUN_801D8DE8(0x4C, 0)`) for a party seat.
        if q >= 0x1B && actor.battle_monster_id.is_none() {
            self.battle.move_label_closed = false;
        }
        let actor = &self.actors[i];
        // Resolve the clip + the committed id (post-rewrite).
        let (clip, committed) = match resolve_staged_anim(q) {
            StagedAnimTarget::ArtBank { record, slot } if actor.battle_art_bank.is_some() => {
                let clip = actor
                    .battle_art_bank
                    .as_ref()
                    .and_then(|b| b.get(record as usize))
                    .and_then(|c| c.clone());
                if clip.is_none() {
                    log::warn!(
                        "battle actor {i}: staged art id {q:#04x} -> bank record {record} \
                         carries no clip (zero-length commit)"
                    );
                }
                (clip, slot)
            }
            // Direct entries - and, for an actor without an art bank (a
            // monster), ids >= 0x10 too: monster anim ids are archive entry
            // indices across the whole range.
            _ => {
                let clip = actor
                    .battle_action_clips
                    .as_ref()
                    .and_then(|cl| cl.get(q as usize))
                    .and_then(|c| c.clone());
                (clip, q)
            }
        };
        // The bank record's keyframe decode (`jal 0x8002B28C` at
        // `0x8004BCC8`): every party commit of an id `>= 0x10` reaches it,
        // the art constants through the name label and the rest (a starter,
        // the SpecialStarter) by the `sltiu 0x1B` branch to `0x8004BC4C`.
        // The record's `"ME"` stream comes out of the side-band slot, the
        // pass's own CPU work, ahead of the shout below and behind the
        // SpecialStarter's voice.
        // REF: FUN_8002B28C
        if q >= 0x10
            && (self.toggles.battle_me_decode_cost || self.toggles.battle_derived_frame_cost)
            && self.actors[i].battle_monster_id.is_none()
            && let Some(c) = clip.as_ref()
        {
            let parts = match c.variant_track.stream_parts {
                0 => c.part_count as u32,
                n => u32::from(n),
            };
            if self.toggles.battle_me_decode_cost {
                // The reader's own count on the entry the clip was read
                // from, else the per-part-frame law.
                let w = match c.variant_track.stream_decode_steps {
                    0 => legaia_engine_battle_loop::frame_clock::me_decode_work(
                        parts,
                        c.frame_count as u32,
                        self.toggles.battle_cd_timing,
                    ),
                    steps => legaia_engine_battle_loop::frame_clock::me_decode_steps_work(
                        steps,
                        self.toggles.battle_cd_timing,
                    ),
                };
                // The commit's own work beside the decode, which the console
                // clock reads off the same frames
                // (`frame_clock::ART_COMMIT_OWN_HBLANKS`). PCSX-Redux's
                // decode rate was fitted on whole commit passes and holds it.
                let own = match self.toggles.battle_cd_timing {
                    legaia_engine_battle_loop::frame_clock::CdTiming::PcsxRedux => 0,
                    _ => legaia_engine_battle_loop::frame_clock::ART_COMMIT_OWN_HBLANKS,
                };
                self.battle.me_decode_work = self.battle.me_decode_work.saturating_add(w);
                // Beside the decode, not in it: a shout's `CdlSetloc` is timed
                // off the decode alone (`World::time_mednafen_shout`).
                self.battle.art_commit_work = self.battle.art_commit_work.saturating_add(own);
            }
            // The same in cycles for the tables that price whole frames: the
            // reader's count on the entry, else the mean a part-frame.
            self.battle.me_decode_cycles += match c.variant_track.stream_decode_steps {
                0 => legaia_engine_battle_loop::derived_cost::me_decode_cycles(
                    parts,
                    c.frame_count as u32,
                ),
                steps => legaia_engine_battle_loop::derived_cost::me_decode_steps_cycles(steps),
            };
        }
        // The entry's solo / freeze byte (`+0x87`): a non-zero value is
        // handed to `FUN_8004E13C` right after the loop-window seed
        // (`0x8004BE18..0x8004BE2C`), which stores it into battle ctx
        // `+0x243` (`sb s0,0x243` at `0x8004E2C0`) - the marker the art
        // constant's rate arm reads (`ctx[+0x243]` armed -> quarter speed)
        // and the SM's Done arm clears. The routine's other half dims every
        // live bystander (`+0x21C = 1`, [`Self::sweep_solo_bystanders`]).
        // The value-2 arm (`0x8004E254..0x8004E2B4`): when the byte is `2`,
        // the previous `+0x243` was not, and the acting seat `ctx[+0x13]` is
        // a party one, it re-seeds the camera's yaw counter `ctx[+0x6DA] =
        // (rand() % 2) * 0x800 + 0x280` and zeroes the framing style
        // `ctx[+0xD]` - the swing camera's per-swing side. The counter is the
        // camera's (`BattleCamInputs::swing_reseed`); the style byte is the
        // live one both hosts feed it from.
        // PORT: FUN_8004E13C (the `+0x243` store, the value-2 re-seed and the `ctx[+0x26D]` coin)
        // The shout site (`0x8004BCF0..0x8004BD6C`): a party seat committing
        // a staged id `>= 0x10` asks the arts-voice selector when the byte
        // before the cursor is the known-art starter, or under the solo
        // latch - read here, ahead of this commit's own store below.
        if q >= 0x10 && self.actors[i].battle_monster_id.is_none() {
            // The same install clears the seat's whole history-ring id
            // column (`sb zero,0x1fb(v0)` over `0..0x20`,
            // `0x8004BCD4..0x8004BCE8`) before the shout: every entry fails
            // the ghost walk's `id >= 0x11` gate until the passes after this
            // commit refill it, so an art's ghosts go out at each new art and
            // come back one ring depth at a time (Tri-Somersault's two at
            // `step` and `2 * step` passes into the next swing).
            for f in self.actors[i].battle_pose_history.iter_mut() {
                f.ghost_eligible = false;
            }
            let latch = self.battle_ctx.gauge_rearm_latch;
            self.emit_commit_arts_shout(i, latch);
        }
        let solo = clip.as_ref().and_then(|c| c.entry_solo_flag()).unwrap_or(0);
        self.commit_solo_handoff(solo);
        let a = &mut self.actors[i];
        // The FUN_8004AD80 rewrite: both id fields hold the committed slot
        // number, so the SM's equality checks compare post-rewrite values.
        a.battle.queued_anim = committed;
        a.battle.current_anim = committed;
        // Retail keeps ONE staged-anim channel. The hit reaction is written
        // into the same `actor[+0x1DA]` byte the action SM stages into
        // (`FUN_800402F4` `0x80042118` knockdown / `0x80042124` flinch), and
        // this commit copies `+0x1DA` into `+0x1DB` unconditionally
        // (`FUN_8004AD80` `0x8004AEB0..0x8004AEB8`) - there is no reaction
        // guard anywhere on that path, and even the knockdown -> get-up chain
        // runs by writing `+0x1DA = +0x1F2` (`0x8004B690`). So a freshly
        // staged record REPLACES an in-flight reaction; it is not swallowed
        // by it. Swallowing it left a hit party member playing knockdown /
        // get-up through its own attack turn - walking to the target and back
        // lying on the ground, with the approach clip and every weapon swing
        // dropped. Dropping the latch here also stops the end-of-clip get-up
        // chain in `tick_battle_animations` from stealing the clip back.
        a.battle_reaction = None;
        a.battle_reaction_entry = None;
        a.battle_reaction_next = None;
        // A reaction staged ahead of this commit shared its `+0x1DA` with
        // the byte this commit installs, and this one was written last.
        a.battle_reaction_stage = None;
        // The walk (action tag 1) loops until the SM stages something else
        // (AttackShortStep clears it to 0 on arrival). Keyed on the clip's
        // own tag, not its id: a party file's walk is entry 1, but a
        // monster's is wherever its record put the tag-1 entry, and the SM
        // stages that index (`monster_action_by_tag`). Engine assumption -
        // the loop-vs-once bit retail derives from the record kind isn't
        // modelled on MonsterAnimation.
        //
        // The summon creature is the exception that shows the rule: retail's
        // natural-end path calls the commit unconditionally
        // (`0x80047B30..0x80047B58`), so with `+0x1DA == +0x1D9` the clip
        // replays, and nothing stages the creature back to idle - a cast
        // module bumps `+0x1DA` from the clip still playing (PROT 0907's arm
        // 8 moves `1` to `2`). Every creature clip therefore loops.
        let creature = self.casting.summon_actor_slot == Some(i as u8);
        let a = &mut self.actors[i];
        let player = clip.as_ref().and_then(|c| {
            if creature || c.action_id == legaia_engine_battle_vm::battle_action::WALK_TAG {
                legaia_engine_battle::battle_anim::MonsterAnimPlayer::new(c)
            } else {
                legaia_engine_battle::battle_anim::MonsterAnimPlayer::new_one_shot(c)
            }
        });
        match player {
            Some(p) => {
                log::debug!(
                    "battle anim: slot {i} commits {committed:#04x} (staged {q:#04x}): {} frames, loop window {:?}, events {:?}, power {:?}, lock {:?}, speed {}",
                    p.frame_count(),
                    clip.as_ref().and_then(|c| c.entry_loop_window()),
                    clip.as_ref().and_then(|c| c.entry_event_frames()),
                    clip.as_ref().and_then(|c| c.entry_power_run()),
                    clip.as_ref().and_then(|c| c.entry_event_commit_lock()),
                    p.root_speed()
                );
                // `+0x21B = entry[+0x84]` (`0x8004BDEC..0x8004BDF4`); the
                // player seeds `+0x176` from the same byte.
                if mirrors_loop {
                    a.battle.hit_count_bound = p.entry_loop_count();
                }
                a.battle_animation = Some(p);
                a.battle_pose = None;
                // The marker keeps the SM's per-frame pose() requests from
                // stealing the player. A looping walk never finishes, so its
                // marker is released by the next staged id (AttackShortStep
                // clears the queue to 0 on arrival).
                a.battle_staged_anim = Some(committed);
                // Anim record committed: install its effect script and zero
                // the effect-script cursor (retail FUN_8004AD80,
                // `sb zero,0x1f5` right after the record install).
                a.battle_effect_script = clip
                    .as_ref()
                    .map(|c| c.effect_script.clone())
                    .filter(|s| !s.is_empty());
                a.battle_effect_cursor = 0;
                a.battle_anim_cue_cursor = 0;
                a.battle_clip_commits = a.battle_clip_commits.wrapping_add(1);
            }
            None => {
                // No usable clip: a zero-length swing - nothing plays, the
                // latch above is already clear so the attack chain's read
                // gate is open; the live loop resolves the byte's hits at
                // stage time (`World::resolve_zero_length_clip_hits`).
            }
        }
    }

    /// Queue the retail hit reaction on a damaged battle actor, mirroring the
    /// damage primitive `FUN_800402F4`: a surviving target with no get-up
    /// entry plays the light flinch (`+0x1EF`, then straight back to idle);
    /// any other hit plays the knockdown (`+0x1F1`, which falls back to the
    /// flinch entry on an actor without one), whose natural end runs the
    /// commit's clip-tag ladder (`world::battle::clip_ladder`): the get-up
    /// while the actor lives, a downed party member's `7` -> `8` chain, a
    /// dead monster's death arm. No-op for actors without installed action
    /// clips (or without the needed entries).
    // PORT: FUN_800402F4 (damage-arm reaction staging: `+0x1DA = +0x1EF` for
    // a surviving no-get-up target, else `+0x1DA = +0x1F1`; the `+0x1EF..
    // +0x1F3` tag->entry map is built by FUN_80054CB0 / FUN_80053CB8).
    ///
    /// The primitive stages and never commits: `+0x1DC |= 1` on both arms,
    /// and `|= 4` (idle at the end) on the flinch arm
    /// (`0x80042124..0x80042170`); the seat's next node tick commits it
    /// ([`Self::stage_battle_reaction_entry`]).
    pub fn queue_battle_reaction(&mut self, slot: usize, survives: bool) {
        if let Some(entry) = self.battle_reaction_entry_for(slot, survives) {
            let flinch = self
                .battle_reaction_map(slot)
                .is_some_and(|m| m[0] == entry && m[2] != entry);
            let bits = if flinch { 5 } else { 1 };
            self.stage_battle_reaction_entry(slot, entry, bits);
        }
    }

    /// The reaction entry [`Self::queue_battle_reaction`] would commit on
    /// actor `slot` - the `+0x1EF` flinch for a survivor without a get-up
    /// entry, the `+0x1F1` knockdown otherwise. `None` without clips.
    pub(in crate::world) fn battle_reaction_entry_for(
        &self,
        slot: usize,
        survives: bool,
    ) -> Option<u8> {
        let map = self.battle_reaction_map(slot)?;
        let has_getup = map[3] != 0
            && self
                .actors
                .get(slot)
                .and_then(|a| a.battle_action_clips.as_ref())
                .and_then(|c| c.get(usize::from(map[3])))
                .and_then(|c| c.as_ref())
                .is_some_and(|c| c.frame_count > 0);
        Some(if survives && !has_getup {
            map[0]
        } else {
            map[2]
        })
    }

    /// The action **tag** of every installed action clip of the monster in
    /// `slot`, in entry order - the `+0x4C` table the battle action SM's
    /// `FUN_80050E2C` lookups scan
    /// (`legaia_engine_battle_vm::battle_action::monster_action_by_tag`).
    ///
    /// The clips are installed positionally
    /// (`legaia_actor_formats::monster_archive::animations_by_entry`), so a clip's
    /// index is its entry index and its `action_id` is the entry's first
    /// byte. A hole - an entry with no decodable stream - has no byte to
    /// report and reads as [`legaia_actor_formats::monster_archive::NO_ACTION_ENTRY`],
    /// which no searched tag equals; PROT 0867 carries no holes, so the list
    /// is the record's own. `None` for a party slot, an empty slot, or a
    /// monster whose clips were never installed.
    pub(in crate::world) fn battle_monster_action_tags(&self, slot: u8) -> Option<Vec<u8>> {
        let actor = self.actors.get(usize::from(slot))?;
        actor.battle_monster_id?;
        let clips = actor.battle_action_clips.as_ref()?;
        Some(
            clips
                .iter()
                .map(|c| {
                    c.as_ref().map_or(
                        legaia_actor_formats::monster_archive::NO_ACTION_ENTRY,
                        |c| c.action_id,
                    )
                })
                .collect(),
        )
    }

    /// Install the per-slot battle action clips for actor `slot` (see
    /// [`Actor::battle_action_clips`]). The battle-action SM's `pose()` host
    /// hook then switches `battle_animation` between the idle loop and the
    /// matching action clip. No-ops for out-of-range slots.
    /// Install monster actor `slot`'s clip-morph table (see
    /// [`crate::world::Actor::battle_clip_morphs`]).
    pub fn set_actor_battle_clip_morphs(
        &mut self,
        slot: usize,
        table: std::sync::Arc<Vec<Option<legaia_actor_formats::monster_archive::ClipMorph>>>,
    ) {
        if let Some(actor) = self.actors.get_mut(slot) {
            actor.battle_clip_morphs = Some(table);
        }
    }

    /// Install battle actor `slot`'s four-slot beats
    /// ([`crate::world::Actor::battle_four_slot_beats`]), resolved by the host
    /// from the fight's heap placement.
    pub fn set_actor_battle_four_slot_beats(
        &mut self,
        slot: usize,
        beats: std::sync::Arc<Vec<Option<u8>>>,
    ) {
        if let Some(actor) = self.actors.get_mut(slot) {
            actor.battle_four_slot_beats = Some(beats);
        }
    }

    /// The load-address beat of actor `a`'s committed entry (`+0x1D9`), when
    /// its list is four-slot and the host resolved the placement.
    pub(in crate::world) fn committed_four_slot_beat(a: &crate::world::Actor) -> Option<u8> {
        a.battle_four_slot_beats
            .as_ref()?
            .get(usize::from(a.battle.current_anim))
            .copied()
            .flatten()
    }

    /// The clip-morph lanes battle actor `actor_idx`'s playing clip blends
    /// this frame, with their q12 weights at the clip cursor: the entry's
    /// `+0x04` lane, then `+0x08`, as `FUN_800495C8` walks them. Only lanes
    /// with a non-zero weight are returned, so an empty list means the rest
    /// mesh draws as is.
    ///
    /// PORT: FUN_800495C8 (lane walk: `s4` over `entry+4` / `entry+8`,
    /// `0x80049620..0x80049824`)
    pub fn battle_clip_morph_lanes(
        &self,
        actor_idx: usize,
    ) -> Vec<(&legaia_actor_formats::monster_archive::ClipMorph, i16)> {
        let Some(actor) = self.actors.get(actor_idx) else {
            return Vec::new();
        };
        let (Some(player), Some(table)) = (&actor.battle_animation, &actor.battle_clip_morphs)
        else {
            return Vec::new();
        };
        clip_morph_weights(player, Some(table), player.cursor_sixteenths())
            .into_iter()
            .filter_map(|(ix, w)| Some((table.get((ix as usize).checked_sub(1)?)?.as_ref()?, w)))
            .collect()
    }

    /// What the clip-morph pair walks for battle actor `actor_idx`'s playing
    /// clip, whatever the lanes' weights: the lanes its entry names, their
    /// records and their vertices. `FUN_800495C8` saves and blends every
    /// record of every lane before the draw and `FUN_80049858` copies them
    /// back after it, so the walk costs its vertices on a frame the weight
    /// leaves the mesh at rest
    /// (`legaia_engine_battle_loop::grounded_cost::morph_cycles`).
    ///
    /// REF: FUN_800495C8, FUN_80049858
    pub fn battle_clip_morph_walk(&self, actor_idx: usize) -> (u32, u32, u32) {
        let Some(actor) = self.actors.get(actor_idx) else {
            return (0, 0, 0);
        };
        let (Some(player), Some(table)) = (&actor.battle_animation, &actor.battle_clip_morphs)
        else {
            return (0, 0, 0);
        };
        let mut out = (0, 0, 0);
        for ix in player.morph_lanes() {
            let Some(m) = (ix as usize)
                .checked_sub(1)
                .and_then(|k| table.get(k))
                .and_then(Option::as_ref)
            else {
                continue;
            };
            out.0 += 1;
            out.1 += m.records.len() as u32;
            out.2 += m.records.iter().map(|r| r.deltas.len() as u32).sum::<u32>();
        }
        out
    }

    /// `tmd` with a ghost frame's clip morphs blended in
    /// ([`BattleGhostFrame::morphs`]): the mesh an after-image ghost of
    /// actor `actor_idx` poses and draws. The walk `FUN_80049348` swaps the
    /// node's entry `+0x4C` and cursor `+0x68` to the ring's before each
    /// `jal 0x80048A08` (`0x8004950C`), and the draw's blend reads exactly
    /// those two (`lw v0,0x4c(s8)` at `0x800495FC`, `lhu v1,0x68(s8)` at
    /// `0x80049634`), so the ghost of a morphing clip is morphed at the
    /// ghost's own cursor. `None` when the frame held no active lane.
    ///
    /// REF: FUN_80049348, FUN_800495C8
    pub fn battle_ghost_morphed_tmd(
        &self,
        actor_idx: usize,
        morphs: &[(u32, i16)],
        tmd: &legaia_tmd::Tmd,
    ) -> Option<legaia_tmd::Tmd> {
        let table = self.actors.get(actor_idx)?.battle_clip_morphs.as_ref()?;
        let lanes: Vec<_> = morphs
            .iter()
            .filter_map(|&(ix, w)| Some((table.get((ix as usize).checked_sub(1)?)?.as_ref()?, w)))
            .collect();
        if lanes.is_empty() {
            return None;
        }
        let mut out = tmd.clone();
        legaia_actor_formats::monster_archive::apply_clip_morphs(&mut out, &lanes);
        Some(out)
    }

    /// `tmd` with battle actor `actor_idx`'s active clip morphs blended into
    /// its vertices ([`Self::battle_clip_morph_lanes`],
    /// [`legaia_actor_formats::monster_archive::apply_clip_morphs`]) - the
    /// mesh both play hosts pose and draw this frame. `None` when no lane is
    /// active, so the caller keeps its rest mesh. The clone is retail's
    /// save / blend / restore around the draw (`FUN_800495C8` before it,
    /// `FUN_80049858` after it, `FUN_80048A08`).
    pub fn battle_morphed_tmd(
        &self,
        actor_idx: usize,
        tmd: &legaia_tmd::Tmd,
    ) -> Option<legaia_tmd::Tmd> {
        let lanes = self.battle_clip_morph_lanes(actor_idx);
        if lanes.is_empty() {
            return None;
        }
        let mut out = tmd.clone();
        legaia_actor_formats::monster_archive::apply_clip_morphs(&mut out, &lanes);
        Some(out)
    }

    pub fn set_actor_battle_action_clips(
        &mut self,
        slot: usize,
        clips: std::sync::Arc<Vec<Option<MonsterAnimation>>>,
    ) {
        if let Some(actor) = self.actors.get_mut(slot) {
            actor.battle_action_clips = Some(clips);
            actor.battle_pose = None;
            actor.battle_staged_anim = None;
        }
    }

    /// Install the per-character art-animation bank clips for actor `slot`
    /// (see [`Actor::battle_art_bank`]): index = bank record, content = the
    /// record's `"ME"`-archive keyframe stream expanded per assembled
    /// object. The staged-anim commit resolves ids `>= 0x10` through this
    /// bank exactly like retail `FUN_8004AD80`. No-ops for out-of-range
    /// slots.
    pub fn set_actor_battle_art_bank(
        &mut self,
        slot: usize,
        bank: std::sync::Arc<Vec<Option<MonsterAnimation>>>,
    ) {
        if let Some(actor) = self.actors.get_mut(slot) {
            actor.battle_art_bank = Some(bank);
        }
    }

    /// Switch actor `slot`'s battle animation for a battle-action SM pose
    /// request (the retail `FUN_801D5854(actor, pose_id)` call).
    ///
    /// Pose id → action-stream slot is an engine interpretation: retail's
    /// `FUN_801D5854(actor, 6..9)` selects a camera / presentation program
    /// and writes no anim field. Pose 6 plays slot 0, the idle loop. Poses 7
    /// and 8 play it too: the same-numbered entries are the **downed**
    /// chain - the commit's clip-tag ladder stages entry 7 behind a dead
    /// party member's knockdown and entry 8 behind that
    /// (`world::battle::clip_ladder`), three catalogued states read a dead
    /// party member on entry 8, and none of the action SM's literal `+0x1DA`
    /// stores names 7 or 8 - so a living attacker never plays them. Pose 9
    /// plays nothing: its one caller is case 9's group framing
    /// (`FUN_801D5854(0, 9)` from the run seed and the monster flight's
    /// `0x6A` / `0x6B`), whose arm (`0x801D6EF4..0x801D7134`) frames the
    /// group through `FUN_801DCEAC` and the tween `FUN_801D829C` and, like
    /// the whole routine, stores to no actor field - so party seat `0` is
    /// not handed a clip. Re-requesting the actor's current pose keeps the
    /// playing clip.
    // REF: FUN_801D5854 - the SM's pose dispatch this hook answers; the
    // id->slot mapping is an engine interpretation, not a port of its body.
    pub fn apply_battle_pose(&mut self, slot: usize, pose_id: u8) {
        use legaia_engine_battle_vm::battle_action::Pose;
        // Ready / recover play the idle loop (doc above): fold them into the
        // idle request so the loop is not restarted when the SM switches
        // between them.
        let pose_id = if pose_id == Pose::Ready as u8 || pose_id == Pose::Recover as u8 {
            Pose::Idle as u8
        } else {
            pose_id
        };
        // Case 9 is a framing only (doc above).
        if pose_id == Pose::Defeat as u8 {
            return;
        }
        let seats = self.battle_seat_map();
        let Some(actor) = self.actors.get_mut(slot) else {
            return;
        };
        let Some(clips) = actor.battle_action_clips.clone() else {
            return;
        };
        // An in-flight hit reaction outranks the SM's per-frame pose calls.
        // This channel is the PORT's own idle-restore hook, not retail's
        // staged-anim byte: retail has a single `+0x1DA` stage that the
        // reaction and the SM both write (see `commit_staged_battle_anim`),
        // so there is nothing here to be faithful to - and without the guard
        // the per-frame `pose(Idle)` the attack band issues would cancel
        // every reaction on the frame after it starts.
        if actor.battle_reaction.is_some() {
            return;
        }
        // Same precedence for a staged one-shot (weapon swing / art clip):
        // the SM keeps calling `pose()` every step while the swing plays
        // (idle during the wait states, recover at the band end) - the
        // staged clip owns the player until it finishes
        // (`tick_battle_animations` clears the marker).
        if actor.battle_staged_anim.is_some() {
            return;
        }
        // Monster clip vectors are archive-order (retail resolves monster
        // actions by first-byte search, not by pose id), so only the idle
        // request maps for monster slots; party tables are identity-ordered
        // and accept the full pose set. The side is the engine's seating: a
        // small party's first monster sits below slot `3`.
        if !seats.is_party(u8::try_from(slot).unwrap_or(u8::MAX))
            && pose_id != legaia_engine_battle_vm::battle_action::Pose::Idle as u8
        {
            return;
        }
        if actor.battle_pose == Some(pose_id) {
            return;
        }
        let selected = clips.first().and_then(|c| c.as_ref()).and_then(|clip| {
            legaia_engine_battle::battle_anim::MonsterAnimPlayer::new(clip).map(|p| (p, clip))
        });
        if let Some((mut player, clip)) = selected {
            // Anim record swapped: install its effect script and zero the
            // effect-script cursor (retail FUN_8004AD80, `sb zero,0x1f5`).
            let script = Some(clip.effect_script.clone()).filter(|s| !s.is_empty());
            // The seat's opening phase, drawn at battle setup
            // (`FUN_800513F0`, `0x80051544..0x80051574` and the monster twin
            // at `0x800518D0`): `(rand() % frames) << 4`.
            if let Some(draw) = actor.battle_idle_phase_draw.take()
                && player.is_looping()
            {
                let frames = player.frame_count().max(1);
                actor.pose_frame = Some(player.seat_cursor(((draw % frames) << 4) as u16));
            }
            actor.battle_animation = Some(player);
            actor.battle_pose = Some(pose_id);
            actor.battle_effect_script = script;
            actor.battle_effect_cursor = 0;
            actor.battle_anim_cue_cursor = 0;
        }
    }

    /// Seat battle slot `slot` on its idle loop the way the battle loader
    /// does: clip `0` (its effect script and cue track with it) at the
    /// opening phase the setup drew, `(rand() % frames) << 4` into the node
    /// cursor (`FUN_800513F0`, `sh v1,0x68(s1)` at `0x80051574`, the monster
    /// twin from `0x800518D0`).
    ///
    /// The phase lands here, at setup, and not on the action SM's first
    /// [`Self::apply_battle_pose`] request: that request answers
    /// `FUN_801D5854`, which writes no anim field (its stores go to the
    /// battle context's framing words, none to the actor's
    /// `+0x1D9..+0x1DC` or the node's `+0x68`), so retail's idle runs on
    /// through it. Seated on the loader's player, the request finds the
    /// idle marker and keeps the loop; a body seated only on the render
    /// build's player restarted its idle at the phase on its first action,
    /// a snap every fight showed on each body's first turn. No-op on a slot
    /// without action clips, or with a reaction or a staged clip in flight.
    pub fn seat_battle_setup_idle(&mut self, slot: usize) {
        let Some(a) = self.actors.get_mut(slot) else {
            return;
        };
        if a.battle_action_clips.is_none()
            || a.battle_reaction.is_some()
            || a.battle_staged_anim.is_some()
        {
            return;
        }
        a.battle_pose = None;
        self.apply_battle_pose(
            slot,
            legaia_engine_battle_vm::battle_action::Pose::Idle as u8,
        );
    }

    /// Bind a battle animation player to actor `slot`, resetting its
    /// `pose_frame`. No-ops for out-of-range slots.
    pub fn set_actor_battle_animation(
        &mut self,
        slot: usize,
        player: legaia_engine_battle::battle_anim::MonsterAnimPlayer,
    ) {
        if let Some(actor) = self.actors.get_mut(slot) {
            actor.battle_animation = Some(player);
            actor.pose_frame = None;
        }
    }

    /// A solo commit's bystander sweep: every live seat of the pool's first
    /// seven but the acting seat `ctx[+0x13]` and its target goes to the dim
    /// arm `+0x21C = 1`, which eases its lanes toward `0x20` at weight
    /// `0x1000` until the rate restore `FUN_801E93C8` drops the arm
    /// ([`solo_commit_state`](legaia_engine_battle_vm::battle_formulas::solo_commit_state)).
    /// The sweep reads the acting seat, not the committing body, as retail's
    /// loop does.
    ///
    /// An engine body at rest holds a zero colour word where retail's holds
    /// neutral (`0x20080200`), and the arm walks from the word it finds, so a
    /// dimmed body takes neutral first.
    ///
    /// PORT: FUN_8004E13C (`0x8004E15C..0x8004E24C`, the `+0x21C` sweep)
    pub(in crate::world) fn sweep_solo_bystanders(&mut self) {
        use legaia_engine_battle_vm::battle_formulas::{STATE_DIM, solo_commit_state};
        let seats = self.battle_seat_map();
        let acting_e = self.battle_ctx.active_actor;
        let target_e = self
            .actors
            .get(usize::from(acting_e))
            .map_or(0, |a| a.battle.active_target);
        let acting = self.retail_pool_slot(acting_e);
        let target = self.retail_pool_slot(target_e);
        for r in 0..7u8 {
            let Some(a) = seats
                .engine(r)
                .and_then(|e| self.actors.get_mut(usize::from(e)))
            else {
                continue;
            };
            if !a.active {
                continue;
            }
            let b = &mut a.battle;
            let state = solo_commit_state(r, b.hp, b.render_flag, acting, target);
            if state == STATE_DIM && b.render_flag != STATE_DIM && b.render_color == 0 {
                b.render_color = legaia_engine_battle_vm::battle_impact_fx::IMPACT_NEUTRAL_STATE;
            }
            b.render_flag = state;
        }
    }

    /// Whether seat `i`'s node tick is skipped whole: a seat past the party
    /// (a monster, or the summon creature on seat 7) whose node colour word
    /// reads zero in its low 24 bits (`lw v0,0x74(s5)`, `beq v0,zero,
    /// 0x800480B0` at `0x800474D4..0x800474E0`, behind `sltiu v0,s1,0x3`).
    ///
    /// PORT: FUN_80047430 (`0x80047484..0x800474E0`, the zero-colour skip)
    pub(in crate::world) fn battle_node_tick_skipped(&self, i: usize) -> bool {
        // A creature stood ahead of its seat arm's poll is no node yet.
        if self.summon_seat_behind_poll(i) {
            return true;
        }
        (self.actors[i].battle_monster_id.is_some()
            || self.casting.summon_actor_slot == Some(i as u8))
            && self.actors[i]
                .battle_node_colour_zero
                .unwrap_or_else(|| self.battle_node_colour_is_zero(i))
    }

    /// Whether actor `i` is a summon creature the host stood on entry of a
    /// seat arm that polls ahead of the installer
    /// ([`legaia_engine_battle_loop::module_seat_arm::seat_behind_poll`]):
    /// retail has no node on the seat until the poll lets the arm through,
    /// so the body neither ticks nor draws.
    pub(in crate::world) fn summon_seat_behind_poll(&self, i: usize) -> bool {
        if self.casting.summon_actor_slot != Some(i as u8) {
            return false;
        }
        let entry = self
            .casting
            .summon_stager
            .as_ref()
            .and_then(|st| self.cast_module_for(st.spell_id));
        entry
            .and_then(legaia_engine_cast::cast_module_camera::module_profile)
            .and_then(|p| p.seat_arm)
            .is_some_and(|arm| {
                legaia_engine_battle_loop::module_seat_arm::seat_behind_poll(
                    entry,
                    arm,
                    self.casting.module_phase,
                )
            })
    }

    /// Whether a loop window's rewind re-zeroes seat `i`'s hit index and
    /// effect and cue cursors (`+0x1F4`, `+0x1F5`, `+0x1F6`): a party seat
    /// (`sltiu v0,s1,0x3`) playing dynamic slot `0x11` (`+0x1D9`) under a
    /// latched Hyper / Super constant (`+0x1DB >= 0x2B`), on the multi-cycle
    /// arm's exit (`0x80047840..0x80047878`).
    ///
    /// PORT: FUN_80047430 (`0x80047840..0x80047878`, the loop re-zero gate)
    pub(in crate::world) fn loop_rewind_rezeroes(&self, i: usize) -> bool {
        self.actors.get(i).is_some_and(|a| {
            a.battle_monster_id.is_none()
                && a.battle.current_anim == vm::anim_vm::DYNAMIC_ART_SLOT_B
                && a.battle.latched_anim
                    >= legaia_engine_battle_vm::battle_action::LOOP_REZERO_LATCHED_MIN
        })
    }

    /// The anim tick's walk gates on the battle loader's step byte
    /// `DAT_8007BD71`: the hit walk `FUN_801EC3E4` and the effect-script walk
    /// `FUN_801DEA50` run only at `0xFF`, the battle live
    /// (`0x8004787C..0x80047888`, `0x80047BC8..0x80047BD8`); the cue walk
    /// `FUN_800508DC` at any value above `0x10`, so it runs on under the end
    /// signal `0xFE` (`0x800478C0..0x800478D0`, `0x80047C10..0x80047C20`).
    /// The engine raises the end signal as [`BattleState::end`]; it has no
    /// loader step (its node ticks start once the battle is live), so the cue
    /// walk always runs.
    ///
    /// PORT: FUN_80047430 (`0x8004787C..0x800478D0`, `0x80047BC4..0x80047C20`,
    /// the walk gates)
    pub(in crate::world) fn battle_node_walk_gates(&self) -> NodeWalkGates {
        NodeWalkGates {
            hits_and_effects: self.battle.end.is_none(),
            cues: true,
        }
    }

    /// The Seru-absorb puff at a natural end (`0x80047B5C..0x80047BC0`): once
    /// the commit leaves seat `i` on idle (`+0x1D9 == 0`) at zero HP with a
    /// Seru staged (`ctx[+0x269]`), effect `0x14` rises at its live pair
    /// (`FUN_801DFDF0(0x14, &+0x34, 0)`), and the first such puff of the
    /// action sounds cue `0x1B` (`FUN_8004FCC8`, behind the overlay word
    /// `0x801F698C`).
    ///
    /// PORT: FUN_80047430 (`0x80047B5C..0x80047BC0`, the absorb puff)
    pub(in crate::world) fn absorb_natural_end_puff(&mut self, i: usize) {
        let Some((at, cue)) = self.absorb_puff_plan(i) else {
            return;
        };
        self.try_spawn_effect(ABSORB_PUFF_EFFECT, at, 0);
        if cue {
            self.battle.absorb_cue_latch = true;
            self.dispatch_battle_cue(ABSORB_PUFF_CUE);
        }
    }

    /// What [`Self::absorb_natural_end_puff`] does on seat `i`: `None`, or
    /// the puff's position and whether its cue sounds.
    pub(in crate::world) fn absorb_puff_plan(&self, i: usize) -> Option<([i16; 3], bool)> {
        let a = self.actors.get(i)?;
        // `+0x1D9` is the reaction channel's entry while one plays: a dead
        // monster's knockdown commits its death entry (tag `4`) at the
        // knockdown's natural end, and only the death entry's own end
        // commits idle and puffs. A `rikuroa` film across a kill that
        // absorbs (`captures/w53-E/films/rikuroa_absorb_b3`) puffs and sounds
        // `0x1B` there; testing the action channel alone puffed one clip
        // early, on the knockdown's end.
        if self.battle_current_anim(i) != 0
            || a.battle.hp != 0
            || self.battle_ctx.absorbed_seru == 0
        {
            return None;
        }
        Some((
            [
                a.move_state.world_x,
                a.move_state.world_y,
                a.move_state.world_z,
            ],
            !self.battle.absorb_cue_latch,
        ))
    }

    /// Whether seat `i` stands frozen on its idle this tick: a Stone or Numb
    /// status (`+0x16E & 0x404`) with no committed clip (`+0x1D9 == 0`). The
    /// tick then skips the whole advance (`0x80047638..0x800476D4`, jumping
    /// to the epilogue at `0x800480B0`).
    ///
    /// PORT: FUN_80047430 (`0x80047638..0x80047658`, the frozen-idle gate)
    pub(in crate::world) fn battle_seat_frozen_idle(&self, i: usize) -> bool {
        self.raw_status_word(i as u8)
            & legaia_engine_battle_vm::battle_anim_rate::FROZEN_IDLE_STATUS_BITS
            != 0
            && self
                .actors
                .get(i)
                .is_some_and(|a| a.battle.current_anim == 0 && a.battle_reaction.is_none())
    }

    /// Whether seat `i`'s cursor advances on the halved shift this tick. The
    /// `>> 2` branch is taken only by a **Slowed** actor on idle:
    /// `andi v0,v0,0x1000` on `+0x16E` at `0x800476E0`, then `+0x1D9 == 0`
    /// at `0x800476EC`. Every other actor - idle included - advances on the
    /// `>> 1` branch.
    ///
    /// PORT: FUN_80047430 (`0x800476D8..0x800476F4`, the Slowed-idle gate)
    pub(in crate::world) fn battle_seat_slowed_idle(&self, i: usize) -> bool {
        self.raw_status_word(i as u8) & legaia_engine_battle_vm::battle_anim_rate::SLOW_STATUS_BIT
            != 0
            && self
                .actors
                .get(i)
                .is_some_and(|a| a.battle.current_anim == 0 && a.battle_reaction.is_none())
    }

    /// The anim tick's Rage arm: a party seat whose character record carries
    /// the auto-fight passive (record `+0xF8 & 0x2000`, the Evil Medallion's
    /// Rage) is stamped every advancing tick with the delegation group
    /// `+0x16E |= 0x380` - which hands its command to the delegated auto-fill
    /// and makes the tint pass draw it in the `0xF020F0` status colour - and
    /// with the tint words `+0x04 = 0x3FF00000`, `+0x0C = 0x1000`. A raised
    /// impact selector `+0x21F` is cleared. Skipped once the battle-end
    /// signal is up (`DAT_8007BD71 == 0xFE`) and while a presentation arm
    /// owns the body (`+0x21C != 0`).
    ///
    /// ```text
    /// 80047f40  andi v0,v0,0x2000      ; record +0xF8 (0x80084140 + id*0x414 + 0x6C0)
    /// 80047f58  beq v1,0xfe,...        ; DAT_8007BD71: battle over
    /// 80047f68  bne +0x21C,zero,...    ; presentation arm
    /// 80047f70  lui v0,0x3ff0 / sw v0,0x4(s2)
    /// 80047f78  li v0,0x1000 / sw v0,0xc(s2)
    /// 80047f88  ori v0,v0,0x380        ; the sh in the delay slot always stores
    /// 80047f94  sb zero,0x21f(s2)      ; only when +0x21F was set
    /// ```
    ///
    /// The frozen-idle exit (Stone / Numb) jumps past it, as the caller does.
    ///
    /// PORT: FUN_80047430 (`0x80047F10..0x80047F98`, the Rage arm)
    pub(in crate::world) fn stamp_rage_delegation(&mut self, slot: usize) {
        const RAGE_BIT: u32 = 0x2000;
        if slot >= usize::from(self.party.party_count.min(3)) || self.battle.end.is_some() {
            return;
        }
        let rslot = self.party_roster_slot(slot);
        let Some(member) = self.party.roster.members.get(rslot) else {
            return;
        };
        let bits = member.ability_bits();
        if u32::from_le_bytes([bits[4], bits[5], bits[6], bits[7]]) & RAGE_BIT == 0 {
            return;
        }
        let Some(actor) = self.actors.get_mut(slot) else {
            return;
        };
        let b = &mut actor.battle;
        if b.render_flag != 0 {
            return;
        }
        b.render_color = 0x3FF0_0000;
        b.render_blend = 0x1000;
        b.field_flags |= 0x0380;
        b.impact_state = 0;
    }
}

/// One `FUN_8004CCD4` pass over a party seat's model table, then the draw
/// set the draw pass `FUN_80048A08` reads off it for the playing stream's
/// channels. A seat with no table, or a clip that records no stream part
/// count (a synthetic clip), draws every object.
// REF: FUN_80048A08 (the draw count: `c < **(entry + 0x88)`)
pub(in crate::world) fn step_model_table(
    table: &mut Option<legaia_engine_battle::battle_attach_swap::BattleModelTable>,
    drawn: &mut Option<Vec<bool>>,
    track: legaia_actor_formats::monster_archive::VariantTrack,
    frame: i16,
) {
    *drawn = match table.as_mut() {
        Some(t) if track.stream_parts != 0 => {
            t.step(&track.windows, frame, track.stream_parts);
            Some(t.drawn_objects(usize::from(track.stream_parts)))
        }
        _ => None,
    };
}

/// Place the object a cast module's table store moved onto a channel
/// (`CastFxState::creature_channel_object`) at that channel's pose: the draw
/// reads the channel's entry, and the object's own stands past the stream. The
/// object may sit past every stream's part count, so no pose entry reaches it
/// yet: Jedo's scythe is object 22 over clips of 22 parts (channel 6 draws it
/// from clip 4 on), and left without an entry it stood unposed at the body's
/// origin natively and collapsed on the browser page, which poses an object
/// only from its own entry. Every pose a creature shows takes it, a commit's
/// first keyframe too: Ozma's sword kept the clip before's channel for a pass.
pub(in crate::world) fn place_channel_object(
    pose: &mut legaia_anm::PoseFrame,
    moved: Option<(u8, u8)>,
) {
    if let Some((channel, object)) = moved
        && let Some(&placed) = pose.bone_outputs.get(usize::from(channel))
    {
        let object = usize::from(object);
        if pose.bone_outputs.len() <= object {
            pose.bone_outputs.resize(object + 1, placed);
        }
        pose.bone_outputs[object] = placed;
    }
}

/// A playing entry's clip-morph lanes with their weights at node cursor
/// `phase` (sixteenths), `(lane, weight)` with the lane 1-based as the entry holds it, in
/// `FUN_800495C8`'s order and without the zero weights. Empty without a
/// morph table.
pub(in crate::world) fn clip_morph_weights(
    player: &legaia_engine_battle::battle_anim::MonsterAnimPlayer,
    table: Option<&Vec<Option<legaia_actor_formats::monster_archive::ClipMorph>>>,
    phase: u16,
) -> Vec<(u32, i16)> {
    let Some(table) = table else {
        return Vec::new();
    };
    let phase = phase as i16;
    let mut out = Vec::new();
    for ix in player.morph_lanes() {
        let Some(m) = (ix as usize)
            .checked_sub(1)
            .and_then(|k| table.get(k))
            .and_then(Option::as_ref)
        else {
            continue;
        };
        let w = legaia_actor_formats::monster_archive::clip_morph_weight(m.keys, phase);
        if w != 0 {
            out.push((ix, w));
        }
    }
    out
}

/// The Seru-absorb puff's effect (`li a0,0x14` at `0x80047B94`).
const ABSORB_PUFF_EFFECT: u8 = 0x14;
/// Its one-shot cue (`li a0,0x1b` at `0x80047BC0`).
const ABSORB_PUFF_CUE: u16 = 0x1B;

/// The anim tick's walk gates ([`World::battle_node_walk_gates`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeWalkGates {
    /// The hit walk and the effect-script walk run.
    pub hits_and_effects: bool,
    /// The cue walk runs.
    pub cues: bool,
}

#[cfg(feature = "test-drivers")]
impl World {
    /// Commit seat `i`'s staged action clip as a clip boundary does
    /// (`FUN_8004AD80`, [`Self::commit_staged_battle_anim_at_boundary`]).
    pub fn drive_commit_staged_battle_anim(&mut self, i: usize) {
        self.commit_staged_battle_anim_at_boundary(i);
    }

    /// Hand a committed entry's `+0x87` solo byte `v` to the bystander sweep
    /// (`FUN_8004E13C`, [`Self::commit_solo_handoff`]).
    pub fn drive_commit_solo_handoff(&mut self, v: u8) {
        self.commit_solo_handoff(v);
    }
}

//! Battle **end presentation** - what retail draws between the last combatant
//! falling and the field reloading. The results sequencer `FUN_8004E568`
//! runs every frame the battle-end signal `DAT_8007BD71 == 0xFE` is up
//! (`FUN_80046A20` `0x800470D0..0x800470E8`), the action SM does not
//! (`0x80047040`), and the battle only exits once the sequencer's phase
//! halfword `ctx[+0x6CE]` reaches `0x43` (`0x80046DAC`).
//!
//! PORT: FUN_8004e568 (the presentation half - the phase walk, the pose
//! tier + pose pick, the results hold, the exit fade; the reward arithmetic
//! it also carries is `battle_formulas::victory` / `World::apply_battle_loot`
//! and the level-up applier is `levelup`).
//! REF: FUN_80046a20 (the `ctx[+0x6CE] >= 0x43` exit gate)
//!
//! # The retail timeline (disassembly + a PCSX-Redux poll, N=1)
//!
//! `_DAT_8007BD2C` is both the wipe cause the `0x5A` gate writes and the
//! sequencer's phase word: a **victory** (`0`) walks the jump table at
//! `0x800152FC` as `0 -> 2 -> 4 -> 5` - phase 0 picks the pose tier and
//! kicks the hero's `monster.snd` voice clip into VAB slot 7, phase 2 waits
//! for the CD then streams PROT 0889 (the level-up jingle bank) toward slot
//! 11, phase 4 waits again and installs it, setting `DAT_8007BD60 |= 0x80`;
//! a **party wipe** (`5`) lands on phase 5 at once with that bit clear,
//! which is what selects the annihilated arm (`0x8004F8C0`). Through phases
//! `0..=4` the pose actor is framed at `FUN_801D5854(seat, 8)`; on the
//! `rim_elm_gimard_victory` state that load window measures **80 vsyncs**
//! (signal at v322, results frame at v402; `autorun_victory_timeline.lua`).
//!
//! The results frame (`ctx[+0x6CE]` `0 -> 1`, `0x8004EEB4..0x8004F73C`)
//! sets story flag `0x35`, bumps the round counter, stages the chosen pose
//! id into the pose actor's `+0x1DA` with `+0x1DC |= 2`, seeds the hold
//! timer `0x8007BD6C = 0`, floors every downed member's HP at 1, credits
//! XP / gold / the drop, runs the level-up applier, opens the result window
//! (`FUN_801D8DE8(0x41)`), and - when any member levelled - fires cue `0x50`
//! and the level-up window `0x44 + mask`. The hold then counts one per
//! vsync; at `0x100` (with the field preload `ctx[+0xB]` settled) the
//! exit fade template (kind 2, `0x40` frames, black -> white; kind 2 is the
//! `B - F` blend, so the scene fades **to black**) is spawned and the
//! phase halfword starts counting from 2 (`0x8004FC6C`); the exit gate
//! fires at `0x43`. Measured: fade at v657 (= results + 255), exit at v723
//! (= fade + 66).
//!
//! The pose actor is `ctx[+0x13]` (`lbu s8,0x13(a0)` at `0x8004E5A4`, `a0` the
//! battle context `*0x8007BD24`), the acting slot: the member who landed the
//! last action poses, not the leader. The action SM's victory arm writes it
//! last (`FUN_801E295C` runs with `s5 = ctx + 0x11`, so its `sb v1,0x2(s5)`
//! stores are `ctx[+0x13]`): it keeps a living acting actor (`0x801E6690`),
//! re-picks a dead one with `rand() % party_count` (`0x801E66EC`), and forces
//! seat `2` when the formation's first monster is `0xB3` and seat `1` when it
//! is `0xB4` (`0x801E6740` / `0x801E6760`) - Songi's fights - before it arms
//! that seat's win-pose archive (`FUN_80055B4C(char * 3 - 1)`, `0x801E678C`).
//! The engine runs that arm as `battle_action::end_of_action`'s
//! `victory_pose_fixup`, which leaves the seat in `World::battle_ctx`'s
//! `active_actor`; [`World::begin_battle_end_sequence`] seats the pose
//! there. The three-member capture of the results frame
//! (`noa_levelup_banner`: Noa levelled, seat 0 carries the staged pose
//! `0x14`, `ctx[+0x13] == 0`) is a fight Vahn finished.
//!
//! # What the port does with it
//!
//! [`World::begin_battle_end_sequence`] arms a `VictorySequence` (with the
//! pose kernels, `legaia_engine_battle::victory`) where the
//! SM's `BattleComplete` used to call `finish_battle` on the spot, and
//! [`World::tick_battle_end_sequence`] walks it one retail frame per tick
//! while the scene stays in [`SceneMode::Battle`]. The two CD-bound waits are
//! their reads' lengths under each drive's law
//! (`WorldToggles::battle_cd_timing`), or one constant per drive
//! (`VICTORY_LOAD_FRAMES`, `VICTORY_LOAD_FRAMES_SEEKING`) where the
//! `monster.snd` table is not installed. The hero
//! voice clip is the pose's `monster.snd` bank
//! ([`VictorySequence::voice_bank`]), which both hosts stage over slot 7
//! from the sequence's arming (`World::battle_monster_sound_banks`); the pose
//! clip's own cue track keys it (cue `0xA1`, category `7`).
//!
//! An **escape** (`0x66` -> `0x67`) takes the sequencer's `0x67` arm instead
//! (`lbu v1,0x7(a0); li v0,0x67` at `0x8004E63C`): no results, the phase
//! halfword counts up from its battle-start zero by the vsync delta
//! (`0x8004E70C..0x8004E724`) behind the fade the SM's `0x66` arm
//! spawned, and the same `0x43` gate exits. A **party wipe** takes the
//! annihilated arm: the loss window, the same `0x100` hold and fade,
//! every member's HP floored at 1, then the MAIN INIT game-over gate that
//! [`World::finish_battle`] folds. Its framing is the shared tail's
//! `FUN_801D5854(ctx[+0x13], 6)` on whoever acted last - the monster that
//! landed the wiping blow, which stages its `0x22` knockout taunt - with the
//! yaw counter at `0x7C0`, and a boss formation barks once
//! ([`party_wipe_bark`]).

use super::*;
use legaia_engine_battle::battle_events::BattleSfxCue;
use legaia_engine_battle::victory::*;

/// Where a flee leaves the head: the seek-ahead selector's voice file.
fn voice_file_head() -> u32 {
    legaia_engine_battle_vm::battle_cd_drive::XA_FILE_LBA[0]
}

/// The yaw counter `ctx[+0x6DA]` the annihilated arm's results frame stores
/// (`li v0,0x7c0` at `0x8004F920`).
const WIPE_YAW_BASE: i32 = 0x7C0;

impl World {
    /// Re-exported for hosts / tests that pace the sequence.
    pub const VICTORY_LOAD_FRAMES: u16 = VICTORY_LOAD_FRAMES;
    pub const VICTORY_RESULTS_HOLD_FRAMES: u16 = VICTORY_RESULTS_HOLD_FRAMES;
    pub const VICTORY_EXIT_PHASE: u16 = VICTORY_EXIT_PHASE;
    pub const VICTORY_FADE_PHASE_SEED: u16 = VICTORY_FADE_PHASE_SEED;

    /// Arm the end-of-battle presentation for the cause the action SM just
    /// raised. Replaces the immediate `finish_battle` at `BattleComplete`.
    ///
    /// A monster wipe enters the load phases; a wipe lands on the results
    /// frame directly (retail phase 5 with the survived bit clear); an escape
    /// enters the exit hold (the SM's `0x66` arm already spawned the fade).
    /// While the game-over hold is up the repeat `BattleComplete`s the parked
    /// wipe scan keeps raising are consumed exactly as before.
    pub(in crate::world) fn begin_battle_end_sequence(&mut self) {
        if self.game_over_hold {
            self.battle.end = None;
            return;
        }
        if self.battle.victory.is_some() {
            return;
        }
        let cause = self.battle.end.unwrap_or(BattleEndCause::MonsterWipe);
        self.battle.end_read = None;
        // The load hold is three CD waits, so its length is the drive's:
        // PCSX-Redux's answers a seek at once, a console's and Mednafen's
        // take the seeks' time ([`victory_load_window`]).
        let seeking = self.toggles.battle_cd_timing
            != legaia_engine_battle_loop::frame_clock::CdTiming::PcsxRedux;
        // How long the first takes depends on where the selector left the head.
        let (load, stream) = if seeking {
            let char_id = self.victory_seat_char(self.victory_pose_seat(cause));
            let head = self.voice_seek_head_at_victory(victory_stream_end_lba(char_id));
            victory_load_window_from(head, char_id)
        } else {
            victory_load_window(false)
        };
        let phase = match cause {
            BattleEndCause::MonsterWipe => VictoryPhase::Loading { frames_left: load },
            BattleEndCause::PartyWipe => VictoryPhase::Results { hold: 0 },
            // The `0x67` arm counts `ctx[+0x6CE]` from its battle-start
            // zero; only the victory / wipe fade frame seeds it at 2. The
            // sequencer runs behind the action SM (`jal 0x8004E568` at
            // `0x800470E4`), so the signal's own pass adds the first step.
            BattleEndCause::Escaped => VictoryPhase::Exit {
                phase: u16::from(self.battle.pass_step()),
            },
        };
        let mut seq = VictorySequence {
            cause,
            phase,
            pose_actor: self.victory_pose_seat(cause),
            pose_id: None,
            voice_bank: None,
            phase_zero_ran: false,
            window_opened: false,
            stream_landed_at: load - stream,
            stream_cleared: false,
            signal_step: self.battle.pass_step().max(1),
            rest_after_pick: victory_rest_window(seeking),
            reward_wait: 0,
            // A flee's exit waits out the teardown staging's read; the
            // port's instant loads skip it with the other load holds.
            teardown_load: (cause == BattleEndCause::Escaped)
                .then(|| self.teardown_staging(voice_file_head()))
                .flatten(),
            head_request_up: None,
            face_counter: 0,
        };
        // The victory arm's pick is a `ctx[+0x13]` store (`sb v1,0x2(s5)`,
        // `0x801E66EC..0x801E6760`), so the acting slot names the pose seat
        // through the whole sequence, a seeded seat
        // (`BattleState::forced_victory_seat`) included.
        if cause == BattleEndCause::MonsterWipe {
            self.battle_ctx.active_actor = seq.pose_actor as u8;
        }
        match cause {
            // Phase 0 (the pose pick) waits out the side-band stream hold at
            // the sequencer's head ([`Self::run_victory_phase_zero`]).
            BattleEndCause::MonsterWipe => {}
            BattleEndCause::PartyWipe => {
                self.open_battle_results_frame(&mut seq);
            }
            BattleEndCause::Escaped => {
                // Run-away EXP (`WorldToggles::flee_exp`): banked once, here,
                // where every escape path converges. Off is retail's empty
                // flee.
                let banked = self.bank_flee_exp();
                if banked > 0 {
                    log::info!("battle end: escape banked {banked} XP per member");
                }
                // The command-flow escape paths (spell / item) reach here
                // without the SM's `0x66` arm; give them its fade.
                if self.presentation.fade.is_none() {
                    self.spawn_battle_pass_fade(
                        &legaia_engine_system::fade::escape_fade_template(),
                        0,
                    );
                }
            }
        }
        self.battle.victory = Some(seq);
        self.rekey_step_track_on_end();
        // The annihilated arm's opening pass runs on past the hold's add to
        // the bark gate (`0x8004F9DC..0x8004F9F8`, then `0x8004F9FC`), so a
        // wipe whose drive word is already clear barks on its results frame,
        // the signal's own pass.
        // PORT: FUN_8004E568 (`0x8004F9FC..0x8004FAE8`)
        if cause == BattleEndCause::PartyWipe {
            self.try_party_wipe_bark();
        }
    }

    /// Phase 0 of the sequencer (`0x8004E78C..0x8004ED48`), on its first pass
    /// past the side-band stream hold. The sequencer returns from its head
    /// while the request `ctx[+0x26B]` is up (`0x8004E5C0..0x8004E638`), so
    /// the pick's two `rand()` draws come after every pass of that hold has
    /// drawn its own: a retail leg of the Muscle Dome enters state `0x5A`,
    /// holds sixteen passes, and stores its pose on the seventeenth.
    ///
    /// PORT: FUN_8004E568 (phase 0, behind the `ctx[+0x26B]` early exit)
    fn run_victory_phase_zero(&mut self, seq: &mut VictorySequence) {
        seq.phase_zero_ran = true;
        // The pose pick. Retail reads the round count BEFORE the results
        // frame bumps it.
        seq.pose_id = self.pick_victory_pose(seq.pose_actor);
        // ... and streams the pose's voice into VAB slot 7.
        seq.voice_bank = self.victory_voice_bank(seq.pose_actor, seq.pose_id);
        // ... whose read is the clip bank's own span, so the hold's first
        // wait is that read's length and the second read starts behind it.
        if let Some((lba, sectors)) = self.victory_clip_read(seq.voice_bank) {
            let head = victory_stream_end_lba(self.victory_seat_char(seq.pose_actor));
            let end = lba + u32::from(sectors);
            if self.end_drive_seeks() {
                seq.rest_after_pick = victory_cd_wait_seeking(head, lba, sectors, 0);
                // Phase 2 starts the second read behind the clip's transfer.
                let transfer = self.victory_clip_body(seq.voice_bank).map_or(
                    0,
                    legaia_engine_battle_loop::console_cost::spu_bank_transfer_cycles,
                );
                seq.reward_wait = victory_cd_wait_seeking(
                    end,
                    REWARD_BANK_LBA,
                    VICTORY_REWARD_READ_SECTORS,
                    transfer,
                );
            } else {
                seq.rest_after_pick = victory_cd_wait_vsyncs(sectors);
                seq.reward_wait = victory_cd_wait_vsyncs(VICTORY_REWARD_READ_SECTORS);
            }
            self.start_end_read(head, lba, u32::from(sectors));
        }
        // ... and, under the Close camera, pulls the framing depth in
        // (`0x8004ED04..0x8004ED48`).
        let depth = victory_pose_camera_depth(
            self.battle.camera_frame_height,
            self.toggles.battle_camera
                == legaia_engine_system::option_values::BattleCameraOpt::Close,
            self.victory_seat_char(seq.pose_actor),
        );
        self.set_victory_camera_depth(depth);
        // Phase 2's bank install falls on a pass of its own where the two
        // reads are timed apart; a one-span hold has no such pass, and keeps
        // its work here.
        if seq.reward_wait == 0 {
            self.stage_voice_bank_install(seq.voice_bank);
        }
    }

    /// Phase 2's bank install (`FUN_8001E54C(7, ..)` at `0x8004ED68`): the
    /// pass's own work and the clip's transfer to the SPU.
    fn stage_voice_bank_install(&mut self, bank: Option<u16>) {
        let transfer = self.victory_clip_body(bank);
        self.stage_victory_sequencer_work(
            legaia_engine_battle_loop::frame_clock::VICTORY_BANK_PASS_WORK
                + self.spu_bank_wait(transfer),
        );
    }

    /// The VAG bodies' bytes of the clip in `monster.snd` bank `bank`.
    fn victory_clip_body(&self, bank: Option<u16>) -> Option<u32> {
        let bodies = self.tables.monster_snd_bodies.as_ref()?;
        bodies.get(usize::from(bank?)).copied()
    }

    /// How far into a pass of `step` vsyncs the load hold's waits start and
    /// poll ([`victory_wait_from_pass`]): PCSX-Redux's recordings read it as
    /// the pass's own length less one, Mednafen's as nothing.
    fn load_poll_depth(&self, step: u8) -> u8 {
        if self.end_drive_seeks() { 0 } else { step }
    }

    /// The hblanks a pass stands in `SsVabTransCompleted(1)` on a sound bank
    /// whose VAG bodies are `bytes` long. PCSX-Redux finishes the transfer
    /// inside the call.
    ///
    /// REF: FUN_8002630C
    fn spu_bank_wait(&self, bytes: Option<u32>) -> u16 {
        use legaia_engine_battle_loop::console_cost as cc;
        match bytes {
            Some(n) if self.end_drive_seeks() => cc::hblanks(cc::spu_bank_transfer_cycles(n)),
            _ => 0,
        }
    }

    /// The drive under the fight takes time to seek (a console's, Mednafen's).
    fn end_drive_seeks(&self) -> bool {
        self.toggles.battle_cd_timing != legaia_engine_battle_loop::frame_clock::CdTiming::PcsxRedux
    }

    /// The teardown staging with the head at `head`, or `None` where the port
    /// skips its load holds.
    fn teardown_staging(&self, head: u32) -> Option<TeardownLoad> {
        (!self.toggles.skip_load_holds).then(|| {
            TeardownLoad::new(self.end_drive_seeks().then(|| TeardownSeek {
                head,
                scene_lba: self.tables.scene_lba.unwrap_or(0),
            }))
        })
    }

    /// Note a read the results sequencer issues on this pass, whose sectors
    /// the passes under it pay for (`BattleState::end_read`).
    fn start_end_read(&mut self, head: u32, lba: u32, sectors: u32) {
        self.note_end_read(
            self.end_drive_seeks().then_some((head, lba)),
            sectors,
            legaia_engine_battle_loop::grounded_cost::END_READ_AT_CYCLES,
        );
    }

    fn note_end_read(&mut self, place: Option<(u32, u32)>, sectors: u32, sent: u64) {
        self.battle.end_read = Some(legaia_engine_battle_loop::frame_clock::EndRead {
            at: self.clock.display_frames,
            sent,
            sectors,
            place,
        });
    }

    /// The results sequencer's own work on one of its heavy passes, priced
    /// into the pass in flight beside the win pose's decode
    /// (`frame_clock::VICTORY_BANK_PASS_WORK`), under the same toggle: both
    /// are the commit passes' CPU work the census does not count.
    // REF: FUN_8004E568
    fn stage_victory_sequencer_work(&mut self, work: u16) {
        // Read on PCSX-Redux's breakpoint traces, and the same on a console's
        // clock: the retail interpreter runs the two passes of
        // `party_battle_vahn_string_pre`'s end `31` and `33` hblanks over
        // their neighbours there, the decode left out. What Mednafen's own
        // frames hold past that is the sound bank's SPU transfer
        // ([`Self::spu_bank_wait`]).
        if self.toggles.battle_me_decode_cost && self.toggles.battle_sm_frame_cadence {
            self.battle.sequencer_work = self.battle.sequencer_work.saturating_add(work);
        }
    }

    /// The pose seat's character id, `DAT_8007BD10[seat]` (`1` Vahn, `2`
    /// Noa, `3` Gala, `4` Terra), or `0` for a seat outside the party.
    fn victory_seat_char(&self, seat: usize) -> u8 {
        if seat >= usize::from(self.party.party_count) {
            return 0;
        }
        self.party_roster_slot(seat) as u8 + 1
    }

    /// Store the framing depth `ctx[+0x6D0]` the win arm writes, on both of
    /// the port's copies.
    fn set_victory_camera_depth(&mut self, depth: i16) {
        self.battle.camera_frame_height = depth;
        self.battle_ctx.camera_frame_height = depth;
    }

    /// The seat the results sequencer frames and poses: `ctx[+0x13]`, the
    /// acting slot - the port's `battle_ctx.active_actor`.
    ///
    /// - A **victory** runs the action SM's victory arm first, which leaves
    ///   the acting party member there (kept while alive, re-picked when
    ///   dead, forced by the Songi formations); a seat outside the party (a
    ///   formation override on a party too small for it) falls back to the
    ///   leader rather than posing a monster.
    /// - A **party wipe** stores nothing there (the wipe arm of `FUN_801E295C`
    ///   has no `ctx[+0x13]` store), so the sequencer's shared tail
    ///   (`0x8004FC80..0x8004FC90`, `FUN_801D5854(s8, 6)`) frames whoever
    ///   acted last - usually the monster that landed the wiping blow, whose
    ///   knockout taunt the annihilated arm then stages
    ///   ([`Self::stage_wipe_taunt`]). A seat with no actor falls back to the
    ///   leader.
    /// - An **escape** skips the framing (`0x8004E720`); the leader stands in.
    ///
    /// REF: FUN_8004E568 (`lbu s8,0x13(a0)` at `0x8004E5A4`), FUN_801E295C
    /// (the victory arm's `ctx[+0x13]` stores, `0x801E66EC..0x801E6760`)
    fn victory_pose_seat(&self, cause: BattleEndCause) -> usize {
        let seat = match (cause, self.battle.forced_victory_seat) {
            // The retail-compare seed's pose seat.
            (BattleEndCause::MonsterWipe, Some(forced)) => forced,
            _ => self.battle_ctx.active_actor,
        };
        match cause {
            BattleEndCause::MonsterWipe if seat < self.party.party_count => usize::from(seat),
            BattleEndCause::PartyWipe if usize::from(seat) < self.actors.len().min(8) => {
                usize::from(seat)
            }
            _ => 0,
        }
    }

    /// The pose's voice bank (`0x8004ECAC..0x8004ECE4`): the SCUS voice table
    /// row of the pose actor's character, column of the picked pose, less
    /// one: the `monster.snd` bank phase 0 hands `FUN_8003E104` for slot 7.
    /// Phase 2 installs it there (`FUN_8001E54C(7, ..)` at `0x8004ED68`),
    /// over the formation's own slot-7 bank, and the pose clip's cue `0xA1`
    /// keys it ([`World::battle_monster_sound_banks`]).
    ///
    /// PORT: FUN_8004E568 (`0x8004ECAC..0x8004ECE4`, the voice-clip pick)
    fn victory_voice_bank(&self, seat: usize, pose: Option<u8>) -> Option<u16> {
        let table = self.tables.victory_voice_table.as_ref()?;
        let char_id = (self.party_roster_slot(seat) as u8).saturating_add(1);
        legaia_game_tables::victory_pose::victory_voice_bank(table, char_id, pose?)
    }

    /// Where the voice clip opens on the disc and its length in sectors, with
    /// the `monster.snd` index table installed; `None` disc-free, whose hold
    /// stays the one measured span ([`victory_rest_window`]). A bank past the count reads on in retail (the bound only
    /// prints); a span off the end of the resident block, or one too long
    /// to be a clip, is left unpriced.
    ///
    /// REF: FUN_8003E104 (`subu s1,v1,s0` at `0x8003E1DC`, the read's sectors;
    /// the kernel is `vab_multi_bank::bank_read`)
    fn victory_clip_read(&self, bank: Option<u16>) -> Option<(u32, u16)> {
        let index = self.tables.monster_snd_index.as_ref()?;
        let read = legaia_container_formats::vab_multi_bank::bank_read(index, u32::from(bank?))?;
        let sectors = u16::try_from(read.sectors).ok().filter(|&n| n <= 0x7FFF)?;
        Some((MONSTER_SND_LBA.wrapping_add(read.start_sector), sectors))
    }

    /// Phase 0's pose pick (`0x8004E78C..0x8004EAF0`) for `seat`.
    fn pick_victory_pose(&mut self, seat: usize) -> Option<u8> {
        let table = self.tables.victory_pose_table?;
        let actor = self.actors.get(seat)?;
        // The whole `+0x16E` word, tracker included.
        let (hp, hp_max, status) = (
            actor.battle.hp,
            actor.battle.max_hp,
            self.raw_status_word(seat as u8),
        );
        let round = self.battle.monster_ai_state.mode_flags;
        let tier = victory_pose_tier(hp, hp_max, round, status);
        // `DAT_8007BD10[seat]` is 1-based; the roster slot is 0-based.
        let char_id = (self.party_roster_slot(seat) as u8).saturating_add(1);
        let mut rng = || self.next_rand();
        let picked = victory_pose_id(&table, char_id, tier, &mut rng);
        // The held-button select and the Songi override run on the pick
        // (`0x8004EAF4..0x8004EBAC`), after its two draws.
        // `_DAT_8007B850`, the packed held word the select's masks are
        // written in; the pump holds the raw layout.
        let held = u32::from(legaia_engine_system::pad::retail_packed(
            self.input.retail_pad().held as u16,
        ));
        let first_monster = self.formation_slot0_monster_id().unwrap_or(0);
        let pose = picked.map(|p| {
            victory_pose_formation_override(victory_pose_pad_select(p, held), first_monster)
        });
        // A debug seed's pose (`BattleState::forced_victory_pose`), over the
        // pick as the held-button select stands over it.
        let pose = self.battle.forced_victory_pose.or(pose);
        log::info!(
            "battle end: seat {seat} (char {char_id}) hp {hp}/{hp_max} round {round} \
             status {status:#06x} -> pose tier {tier}, win pose {pose:#04x?}"
        );
        pose
    }

    /// One retail frame of the sequence. Runs instead of the action SM.
    pub(in crate::world) fn tick_battle_end_sequence(&mut self) {
        let Some(mut seq) = self.battle.victory else {
            return;
        };
        if seq.cause == BattleEndCause::PartyWipe {
            self.try_party_wipe_bark();
        }
        // The driver's gate stands ahead of the sequencer, whose escape arm
        // ticks the staging: it reads the byte the pass before stored.
        let teardown_reading = seq.teardown_load.is_some();
        if let Some(load) = seq.teardown_load.as_mut() {
            load.tick();
            if self.battle.pass_step() != 0 {
                if !load.step(self.audio.battle_xa_busy_frames != 0) {
                    seq.teardown_load = None;
                } else if load.waited == 0 {
                    let (place, sectors) = (load.place, load.sectors);
                    self.note_end_read(
                        place,
                        sectors,
                        legaia_engine_battle_loop::grounded_cost::END_READ_AT_CYCLES,
                    );
                }
            }
        }
        // The win pose's archive: the transfer SM issues its read on the pass
        // behind the one that raised the request.
        if self.battle.pass_step() != 0
            && seq.head_request_up.is_none()
            && seq.side_band_request_up()
        {
            let char_id = self.victory_seat_char(seq.pose_actor);
            let lba = victory_stream_lba(char_id);
            let place = self.end_drive_seeks().then(|| {
                (
                    self.voice_seek_head_at_victory(victory_stream_end_lba(char_id)),
                    lba,
                )
            });
            self.note_end_read(
                place,
                victory_stream_end_lba(char_id) - lba,
                legaia_engine_battle_loop::grounded_cost::SIDE_BAND_READ_AT_CYCLES,
            );
        }
        if let Some(live) = self.battle.victory.as_mut() {
            live.teardown_load = seq.teardown_load;
        }
        // The sequencer's head reads the request before this pass's stream
        // tick can drop it; the yaw counter's step follows that reading.
        if self.battle.pass_step() != 0 {
            seq.head_request_up = Some(seq.side_band_request_up());
        }
        // The battle tick's head adds the step ahead of the sequencer
        // (`0x80046A58..0x80046A7C`), whose results frame zeroes the sum.
        seq.face_counter = seq
            .face_counter
            .wrapping_add(u16::from(self.battle.pass_step()));
        match seq.phase {
            VictoryPhase::Loading { frames_left } => {
                let pass = self.battle.pass_step() != 0;
                let mut frames_left = frames_left;
                if !seq.phase_zero_ran
                    && ((pass && !seq.side_band_request_up()) || frames_left <= 1)
                {
                    self.run_victory_phase_zero(&mut seq);
                    // The two CD waits phase 0 starts (the voice clip, PROT
                    // 0889) run from this pass, so the results frame follows
                    // the pick, not the signal: at three vsyncs a pass the
                    // pick falls three vsyncs later and the results with it.
                    if pass {
                        frames_left = legaia_engine_battle::victory::victory_wait_from_pass(
                            seq.rest_after_pick,
                            self.load_poll_depth(self.battle.pass_step()),
                        ) + 1;
                    }
                }
                // The stream tick, behind the sequencer in the pass: the
                // archive lands and the request drops, for the next pass's
                // head to read (`VictorySequence::stream_cleared`).
                if pass || frames_left <= 1 {
                    seq.land_stream(frames_left.saturating_sub(1), self.battle.pass_step());
                }
                // `FUN_801D5854(seat, 8)` every load frame (`0x8004EE0C..`).
                self.victory_frame_pose(
                    seq.pose_actor,
                    legaia_engine_battle_vm::battle_action::Pose::Recover,
                );
                // The pass's own depth into its vsyncs comes off the count
                // ([`victory_wait_from_pass`]).
                let polled = if seq.phase_zero_ran {
                    1 + u16::from(self.load_poll_depth(self.battle.pass_step()))
                } else {
                    1
                };
                if frames_left > polled {
                    seq.phase = VictoryPhase::Loading {
                        frames_left: frames_left - 1,
                    };
                } else if self.battle.pass_step() != 0 && seq.reward_wait != 0 {
                    // Phase 2 on the first pass once the clip is in: it
                    // installs the voice bank (`jal 0x8001E54C` at
                    // `0x8004ED68`) and starts the second read, which
                    // phase 4 waits out.
                    self.stage_voice_bank_install(seq.voice_bank);
                    if let Some((lba, sectors)) = self.victory_clip_read(seq.voice_bank) {
                        self.start_end_read(
                            lba + u32::from(sectors),
                            REWARD_BANK_LBA,
                            u32::from(VICTORY_REWARD_READ_SECTORS),
                        );
                    }
                    seq.phase = VictoryPhase::Loading {
                        frames_left: legaia_engine_battle::victory::victory_wait_from_pass(
                            seq.reward_wait,
                            self.load_poll_depth(self.battle.pass_step()),
                        ),
                    };
                    seq.reward_wait = 0;
                } else if self.battle.pass_step() != 0 {
                    // The load window is measured in vsyncs (the CD's), but
                    // the results frame is a sequencer pass: it opens on the
                    // first pass once the loads are in.
                    self.open_battle_results_frame(&mut seq);
                } else {
                    seq.phase = VictoryPhase::Loading { frames_left: 1 };
                }
            }
            VictoryPhase::Results { hold } => {
                // `FUN_801D5854(seat, 6)` every results frame (`0x8004FC90`).
                self.victory_frame_pose(
                    seq.pose_actor,
                    legaia_engine_battle_vm::battle_action::Pose::Idle,
                );
                // `gp+0xA54 += DAT_1F800393` once a sequencer pass
                // (`0x8004F758..0x8004F76C`), tested on the same pass
                // (`0x8004F770..0x8004F77C`); between passes it stands.
                let step = self.battle.pass_step();
                let hold = hold.saturating_add(u16::from(step));
                // ... and with the teardown staging through, whose byte the
                // pass before stored (`lbu v0,0xb(a0)` at `0x8004F784`).
                if step != 0 && hold >= VICTORY_RESULTS_HOLD_FRAMES && !teardown_reading {
                    // The exit fade (`0x8004F7B4..0x8004F7F0` / the wipe
                    // twin at `0x8004FB1C`): the same kind-2 template the
                    // escape teardown spawns - `B - F`, black -> white, a
                    // fade to black both hosts draw off `screen_fade`.
                    // The sequencer runs inside the battle tick, at the head
                    // of actor list `0x8007C34C`; the spawner links the fade
                    // at the list's tail, so the walk ramps it on this pass
                    // and the pass's own frame shows its first step.
                    self.spawn_battle_pass_fade(
                        &legaia_engine_system::fade::escape_fade_template(),
                        0,
                    );
                    if seq.cause == BattleEndCause::PartyWipe {
                        // The annihilated arm floors EVERY member at 1 HP
                        // on this frame (`0x8004FB94..0x8004FBA4`, one
                        // `sh 1,0x14c` per party seat) - a scripted loss
                        // returns to the field with the party standing.
                        self.floor_wiped_party_hp();
                    }
                    // The fade pass stores `2` and falls through to the
                    // tail's `+= DAT_1F800393` (`0x8004F7FC`, then
                    // `0x8004FC50..0x8004FC7C`), so the phase leaves the
                    // pass one step past its seed.
                    seq.phase = VictoryPhase::Exit {
                        phase: VICTORY_FADE_PHASE_SEED + u16::from(step),
                    };
                } else {
                    seq.phase = VictoryPhase::Results { hold };
                }
            }
            VictoryPhase::Exit { phase } => {
                // Once a pass: the frame driver's exit gate reads the
                // halfword first (`slti v0,v0,0x43` at `0x80046DAC`) and the
                // sequencer it calls later in the pass (`jal 0x8004E568` at
                // `0x800470E4`) adds the frame step (`0x8004FC6C..0x8004FC7C`;
                // the escape arm's `0x8004E70C..0x8004E724`). So the pass
                // after the add that reaches `0x43` leaves. One a vsync with
                // the test after the add, the battle left a pass early.
                let step = self.battle.pass_step();
                if step == 0 {
                    return;
                }
                // The gate's other half (`0x80046DC0..0x80046DD4`): while
                // the teardown staging is still reading (`ctx[+0xB]`), the
                // driver stores `0x42` back and runs the frame, whose
                // sequencer pass adds the step again.
                let phase = if phase >= VICTORY_EXIT_PHASE {
                    if !teardown_reading {
                        self.battle.victory = None;
                        self.battle.spoils_frames = 0;
                        self.finish_battle();
                        return;
                    }
                    VICTORY_EXIT_PHASE - 1
                } else {
                    phase
                };
                seq.phase = VictoryPhase::Exit {
                    phase: phase.saturating_add(u16::from(step)),
                };
            }
        }
        self.battle.victory = Some(seq);
    }

    /// The annihilated arm's boss bark, tried on every sequencer pass while
    /// its latch is clear (`0x8004F9FC..0x8004FAE8`): the pass whose drive
    /// word `0x8007BC20` reads below `2` - no battle CD-XA clip still
    /// reading ([`crate::world::AudioState::battle_xa_busy_frames`]) - sets
    /// the latch and fires the bark the battle's first monster names
    /// ([`party_wipe_bark`], whose `0xA9` pick draws `rand()` on that pass).
    /// A formation with no bark sets the latch all the same.
    ///
    /// PORT: FUN_8004E568 (`0x8004F9FC..0x8004FAE8`, the wipe bark's gate)
    fn try_party_wipe_bark(&mut self) {
        if !self.battle.wipe_bark_pending || self.audio.battle_xa_busy_frames != 0 {
            return;
        }
        self.battle.wipe_bark_pending = false;
        let first_monster = self.formation_slot0_monster_id().unwrap_or(0);
        let mut rng = || self.next_rand() as i32;
        if let Some(cue) = party_wipe_bark(first_monster, &mut rng) {
            self.dispatch_battle_cue(cue);
        }
    }

    /// The per-frame camera / pose request the sequencer makes for its pose
    /// actor - the same host path the action SM's `pose()` takes.
    fn victory_frame_pose(
        &mut self,
        seat: usize,
        pose: legaia_engine_battle_vm::battle_action::Pose,
    ) {
        if seat >= self.actors.len() {
            return;
        }
        self.pending_battle_events.push(BattleEvent::Pose {
            actor_id: seat as u8,
            pose,
        });
        self.apply_battle_pose(seat, pose as u8);
    }

    /// The results frame (`ctx[+0x6CE]` `0 -> 1`).
    ///
    /// The window each arm opens is gated on the special-battle word
    /// ([`VictorySequence::window_opened`]); the rewards the win arm credits
    /// are zeroed by the same word inside [`World::apply_battle_loot`].
    ///
    /// PORT: FUN_8004E568 (the two special-word window gates,
    /// `0x8004F614..0x8004F660` and `0x8004F8F0..0x8004F904`)
    fn open_battle_results_frame(&mut self, seq: &mut VictorySequence) {
        // The results frame zeroes the hold `gp+0xA54` and, on the same pass,
        // adds the frame step (`sw zero,0xa54(gp)` at `0x8004F738`, then
        // `0x8004F750..0x8004F76C`; the wipe arm's add at
        // `0x8004F9DC..0x8004F9F8`), so the fade is due one pass sooner than
        // a count started on the next pass. A win reaches its results frame
        // on a sequencer pass (the load window's last), which counts. So does
        // a wipe: the annihilated arm opens on the signal's own pass
        // (`World::begin_battle_end_sequence`), the pass whose `ctx[+0x6CE]`
        // reads `1` with the hold already at the step in a retail recording
        // (`map01_gobu_wipe`: hold `4` on the first vsync of the results
        // hold, `rand()` words aligned with the engine's).
        // PORT: FUN_8004E568 (`0x8004F738..0x8004F76C`, `0x8004F9DC..0x8004F9F8`)
        let hold = u16::from(self.battle.pass_step());
        seq.phase = VictoryPhase::Results { hold };
        seq.window_opened = matches!(
            seq.cause,
            BattleEndCause::MonsterWipe | BattleEndCause::PartyWipe
        ) && self.special_battle_word() == 0;
        // Every window this frame opens spawns at its seat A and glides in
        // (`FUN_801D8DE8`'s default tail arms `FUN_801DB7B0`).
        self.battle.result_windows_glide = seq
            .window_opened
            .then(|| legaia_engine_battle_vm::battle_commit_log::LogLaunch::new(false));
        match seq.cause {
            BattleEndCause::MonsterWipe => {
                // The spoils and the reward windows' build: the sequencer's
                // heaviest pass after phase 0's.
                // Phase 4 installs the reward bank ahead of it (`jal
                // 0x8001E54C` at `0x8004EDC4`).
                self.stage_victory_sequencer_work(
                    legaia_engine_battle_loop::frame_clock::VICTORY_RESULTS_PASS_WORK
                        + self.spu_bank_wait(self.tables.reward_bank_body),
                );
                // The results pass raises `ctx[+0xC]` to `2` on its way out
                // (`0x8004F84C..0x8004F8B0`), and the next one ticks the
                // staging's first state.
                seq.teardown_load =
                    self.teardown_staging(REWARD_BANK_LBA + u32::from(VICTORY_REWARD_READ_SECTORS));
                // `FUN_8003CE08(0x35)` + the round bump (`0x8004EEE4`).
                self.system_flag_set(VICTORY_STORY_FLAG);
                self.advance_battle_mode();
                // Stage the pose clip: `+0x1DA = pose`, `+0x1DC |= 2`
                // (`0x8004EEF8..0x8004EF14`). The commit runs in the
                // animation tick every host reaches.
                if let (Some(id), Some(a)) = (seq.pose_id, self.actors.get_mut(seq.pose_actor)) {
                    a.battle.queued_anim = id;
                    a.battle
                        .flag_bits
                        .set(legaia_engine_battle_vm::battle_action::ActorFlags::ADVANCE_DONE);
                }
                // `sh zero,0x9ea(gp)` at `0x8004EF18`.
                seq.face_counter = 0;
                // The results camera: the yaw counter and the framing
                // depth (`0x8004EF1C..0x8004EF4C`).
                let (yaw, depth) = victory_results_camera(self.victory_seat_char(seq.pose_actor));
                if let Some(cam) = self.battle.camera.as_mut() {
                    cam.set_action_yaw_base(yaw);
                }
                self.set_victory_camera_depth(depth);
                // A standing member whose queued item never ran gets the
                // copy back (`0x8004F354..0x8004F38C`); the floor below
                // reads the pre-floor HP the per-member loop tests first.
                self.refund_unacted_items();
                // A downed member leaves a won battle standing at 1 HP
                // (`0x8004F390..0x8004F398`).
                self.floor_downed_party_hp();
                // Rewards: XP / gold / drop / level-ups, then the windows.
                if let Some(formation) = self.battle.active_formation.clone() {
                    let catalog = std::mem::take(&mut self.tables.monster_catalog);
                    let rewards = self.apply_battle_loot(&formation, &catalog);
                    self.tables.monster_catalog = catalog;
                    let levelled = !rewards.level_ups.is_empty();
                    self.battle.last_rewards = Some(rewards);
                    self.battle.loot_applied = true;
                    if levelled {
                        // `FUN_8004FCC8(0x50)` at `0x8004F6E8`.
                        self.audio.battle_sfx_cues.push(BattleSfxCue {
                            kind: LEVEL_UP_CUE,
                            timing_frames: 0,
                            actor_slot: seq.pose_actor as u8,
                            target_slot: seq.pose_actor as u8,
                        });
                    }
                }
                self.battle.spoils_frames =
                    VICTORY_RESULTS_HOLD_FRAMES.saturating_add(VICTORY_EXIT_PHASE);
            }
            BattleEndCause::PartyWipe => {
                // The annihilated arm (`0x8004F8C0..`): the loss window
                // (`FUN_801D8DE8(0x42)`) and the same hold; the HP floor
                // waits for the fade frame.
                self.battle.spoils_frames =
                    VICTORY_RESULTS_HOLD_FRAMES.saturating_add(VICTORY_EXIT_PHASE);
                // The yaw counter the in-fight framing of the pose actor
                // reads (`li v0,0x7c0; sh v0,0x4(s4)`, `s4 = ctx + 0x6D6`, at
                // `0x8004F920`).
                if let Some(cam) = self.battle.camera.as_mut() {
                    cam.set_action_yaw_base(WIPE_YAW_BASE);
                }
                self.stage_wipe_taunt(seq.pose_actor);
                // The boss bark's latch `gp+0xA3C` cleared (`0x8004F9C8`);
                // the sequencer's passes fire it (`Self::try_party_wipe_bark`).
                self.battle.wipe_bark_pending = true;
            }
            BattleEndCause::Escaped => {}
        }
    }

    /// The annihilated arm's taunt (`0x8004F928..0x8004F9C4`): when the pose
    /// actor is a monster, its first action entry tagged `0x22` - the
    /// knockout taunt the action SM withholds from the wiping blow
    /// (`battle_action::attack::stage_ko_taunt`) - is staged there with the
    /// stage latch (`sb s4,0x1da(s3)`, `+0x1DC |= 2`) unless it is already
    /// the committed clip (`+0x1D9`). A monster with no such entry stays on
    /// its clip. The arm also stores `+0x1FA = 2`, the counter the commit
    /// counts down, which no end-sequence reader consults.
    ///
    /// Retail indexes the monster table with `ctx[+0x13] - 3` unguarded; a
    /// party seat there would read past the table's head, so the port
    /// stages nothing for one.
    ///
    /// PORT: FUN_8004E568 (`0x8004F928..0x8004F9C4`, the wipe taunt)
    fn stage_wipe_taunt(&mut self, seat: usize) {
        use legaia_engine_battle_vm::battle_action::{ActorFlags, KO_TAUNT_TAG};
        let Ok(slot) = u8::try_from(seat) else {
            return;
        };
        if self.battle_seat_map().is_party(slot) {
            return;
        }
        let Some(taunt) = self.battle_monster_action_tags(slot).and_then(|tags| {
            legaia_actor_formats::monster_archive::find_action_by_tag(&tags, KO_TAUNT_TAG)
        }) else {
            return;
        };
        let a = &mut self.actors[seat].battle;
        if a.current_anim != taunt {
            a.queued_anim = taunt;
            a.flag_bits.set(ActorFlags::ADVANCE_DONE);
        }
    }

    /// The win arm's unspent-item refund (`0x8004F354..0x8004F38C`), inside
    /// the per-member spoils loop, after the level-up applier: a seat that
    /// is standing (`+0x14C != 0`, else `beq a1,zero,0x8004F390` takes the
    /// HP floor instead) and not Stoned (`+0x16E & 4`, else the loop skips
    /// at `0x8004F248`), whose initiative key `+0x16C` is still unspent and
    /// whose committed category `+0x1DE` is Item, hands the reserved id
    /// `+0x1DF` back through `FUN_800421D4(id, 1)` (`0x8004F380`).
    ///
    /// The window's commit takes the copy out of the bag; the effect lands
    /// only when the member's turn dispatches. So a battle that ends before
    /// that turn - the last monster killed by an earlier actor, or fled on
    /// its own turn - returns the item rather than eating it. A seat that
    /// falls before its turn gets the same refund from the turn picker's
    /// dead-slot sweep (`World::next_combatant_by_initiative`).
    ///
    /// PORT: FUN_8004E568 (`0x8004F354..0x8004F38C`, the queued-item refund)
    pub(in crate::world) fn refund_unacted_items(&mut self) {
        use legaia_engine_battle_loop::round_flow::PendingPartyAction;
        const STONE_WORD_BIT: u16 = 0x0004;
        for slot in self.party_floor_seats() {
            let stoned = self.raw_status_word(slot as u8) & STONE_WORD_BIT != 0;
            let b = &self.actors[slot].battle;
            if b.hp == 0
                || stoned
                || b.init_key == 0
                || b.action_category
                    != legaia_engine_battle_vm::battle_action::ActionCategory::Item.as_byte()
            {
                continue;
            }
            if let Some(Some(PendingPartyAction::Item { item_id, .. })) = self
                .battle
                .round_flow
                .pending
                .get_mut(slot)
                .map(Option::take)
            {
                let _ = self.party.inventory.add(item_id, 1);
            }
        }
    }

    /// The win arm's HP floor (`0x8004F224..0x8004F3B8`): a party seat whose
    /// `actor[+0x14C]` reads `0` (`beq a1,zero,0x8004F390`) gets `1` there
    /// and in its roster record's current HP (`+0x6CE`); a standing seat
    /// keeps its HP. Mirrored onto the world liveness so the field return
    /// sees a standing member.
    fn floor_downed_party_hp(&mut self) {
        for slot in self.party_floor_seats() {
            let b = &mut self.actors[slot].battle;
            if b.max_hp > 0 && b.hp == 0 {
                b.liveness = 1;
                b.set_hp_synced(1);
            }
        }
    }

    /// The annihilated arm's HP floor (`0x8004FB94..0x8004FC30`): for
    /// **every** seat below the party count `ctx[+0]`, unconditionally,
    /// `sh 1,0x14c` (`0x8004FBA4`) and the roster record's current HP `+0x6CE
    /// = 1`, MP `+0x6D2 = actor[+0x150]` and `+0x6D6 = actor[+0x170]` - the
    /// last two are what [`Self::persist_battle_party_hp`] carries at the
    /// teardown. A stone member is floored too: retail tests nothing.
    ///
    /// Retail leaves the readout `+0x172` alone because no battle frame runs
    /// after this one; the port re-syncs it (`set_hp_synced`) so the pair a
    /// later reader sees is never the absorbing `hp != shown` with a zero
    /// accumulator that parks the `0x51` bar-drain gate.
    fn floor_wiped_party_hp(&mut self) {
        for slot in self.party_floor_seats() {
            let b = &mut self.actors[slot].battle;
            b.liveness = 1;
            b.set_hp_synced(1);
        }
    }

    fn party_floor_seats(&self) -> std::ops::Range<usize> {
        0..(self.party.party_count as usize)
            .min(3)
            .min(self.actors.len())
    }
}

#[cfg(feature = "test-drivers")]
impl World {
    /// The win arm's unspent-item refund ([`Self::refund_unacted_items`]),
    /// for the spoils differential.
    pub fn drive_refund_unacted_items(&mut self) {
        self.refund_unacted_items();
    }
}

#[cfg(feature = "test-drivers")]
impl World {
    /// Phase 0 of the armed battle-end sequence at once
    /// (`World::run_victory_phase_zero`), for a differential that calls
    /// retail's sequencer with the side-band request down.
    pub fn run_battle_end_phase_zero(&mut self) {
        if let Some(mut seq) = self.battle.victory {
            self.run_victory_phase_zero(&mut seq);
            self.battle.victory = Some(seq);
        }
    }
}

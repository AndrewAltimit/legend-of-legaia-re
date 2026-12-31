//! `SceneHost::tick`: the per-frame scene step, with the scene-transition hold it advances
//! and the fog-volume light measurement it refreshes.

use super::*;

/// The field init's fixed read at the head of a scene's block, in sectors.
const FIXED_SECTORS: u32 = 40;
/// Each of the BGM poller's reads, a track or a side-band bank.
const POLLER_SECTORS: u32 = 105;
/// The first of a slot-`6` bank's two reads, `0x25800` bytes.
// REF: FUN_800243F0 (0x80024A44..0x80024A4C)
const SLOT6_FIRST_SECTORS: u32 = 75;

impl SceneHost {
    /// Run the scene-transition hold for one tick. `true` while a transition
    /// is parked (the caller skips every drain this tick); `false` when there
    /// is none, or on the tick the hold releases - the parked request is then
    /// back in its pending seat for the drains below to commit.
    ///
    /// A named request (`World::pending_named_scene_transition`) or an
    /// overworld-portal crossing starts a hold. Requests raised while one is
    /// parked are dropped: retail's first packet has already spawned the
    /// actor and copied the destination, and the departing scene is held.
    ///
    /// REF: FUN_8001FD44 (the packet that spawns the actor), FUN_80021934
    ///
    /// `first_slice` says the request came out of a record's first slice, on
    /// the frame its tile spawned it
    /// (`SceneTransitionHold::behind_the_walk`); an overworld entrance's always
    /// does, and a packet sent from the end of the actor walk or past it says
    /// so itself (`World::take_scene_packet_waits_a_walk`).
    fn advance_scene_transition_hold(&mut self, first_slice: bool) -> bool {
        use legaia_engine_field::scene_transition_actor::{HeldTransition, SceneTransitionHold};
        if self.world.scene_transition_hold.is_none() {
            let request =
                if let Some((n, x, z, d)) = self.world.pending_named_scene_transition.take() {
                    HeldTransition::Named(n, x, z, d)
                } else if let Some((dest_index, slot)) = self.world.take_world_map_transition() {
                    if self.play_staged_entrance_record(slot) {
                        return false;
                    }
                    self.run_portal_exit_fade(slot);
                    HeldTransition::Portal(dest_index, slot)
                } else {
                    return false;
                };
            log::info!("scene transition parked behind the streaming actor: {request:?}");
            let mut hold = SceneTransitionHold::new(request);
            let waits_a_walk = self.world.take_scene_packet_waits_a_walk();
            if !self.world.toggles.skip_load_holds {
                if first_slice || waits_a_walk || matches!(hold.request, HeldTransition::Portal(..))
                {
                    hold = hold.behind_the_walk();
                }
                (hold.stream_vsyncs, hold.stream_sectors) =
                    self.departure_chunk_read(&hold.request);
            }
            self.world.scene_transition_hold = Some(hold);
        }
        self.world.pending_named_scene_transition = None;
        while self.world.take_world_map_transition().is_some() {}
        // The actor runs from the actor-list walk, once a game frame with the
        // frame step, and the chunk read runs on every vsync
        // (`SceneTransitionHold::tick_vsync`): the retail-faithful mode's
        // load timing. The default, whose loads are instant, ticks the actor
        // every vsync at a step of one, which hands off a frame sooner.
        let frame = if self.world.toggles.skip_load_holds {
            Some(1)
        } else {
            let dt = self.world.clock.script_frame_delta();
            (dt > 0).then(|| dt.clamp(1, u16::from(u8::MAX)) as u8)
        };
        // State 0 holds while the drive word `_DAT_8007BC20` is non-zero
        // (`0x80021990`, `beq` at `0x800219AC`): a field voice clip still
        // reading (`2`, `FUN_8003D53C` at `0x8003D65C`, cleared at the clip's
        // end by `FUN_8003EE00`) or a seek-ahead's park (`1`,
        // `FUN_8003EAE4` at `0x8003EB78`, cleared by the next clip start).
        // Every shipped seek-ahead reaches its clip before a departure
        // (`engine-core/tests/seek_ahead_departure_disc.rs`), so the park
        // cannot hold a scripted departure for good.
        let start_gate = self.world.field_xa_busy();
        // State 0 parks the battle pre-stage's loader (`sb 0x80` to
        // `DAT_8007B648` at `0x800219A0`), and state 1 polls the drive
        // (`FUN_8003DE7C(1)`): a read the pre-stage left in flight holds the
        // departure until it is done. `map02` -> `stone` stood in state 1 for
        // six vsyncs behind a 4-sector `PLAYER` section read.
        let prestage_left = self.world.battle_prestage_read_left();
        let ticks_this_walk = self
            .world
            .scene_transition_hold
            .as_ref()
            .is_some_and(|h| !h.waits_next_walk);
        if ticks_this_walk && self.world.toggles.field_battle_prestage {
            self.world.park_battle_prestage();
        }
        let Some(hold) = self.world.scene_transition_hold.as_mut() else {
            return false;
        };
        hold.start_gate = start_gate;
        if hold.actor.state <= 1 && prestage_left > 0 {
            hold.hold_stream_at_least(prestage_left);
        }
        if !hold.tick_vsync(frame) {
            return true;
        }
        let hold = self
            .world
            .scene_transition_hold
            .take()
            .expect("checked above");
        log::info!(
            "scene transition committed after {} ticks: {:?}",
            hold.ticks,
            hold.request
        );
        match hold.request {
            HeldTransition::Named(n, x, z, d) => {
                self.world.pending_named_scene_transition = Some((n, x, z, d));
            }
            HeldTransition::Portal(dest_index, slot) => {
                self.world.pending_field_events.push(
                    legaia_engine_field::field_events::FieldEvent::WorldMapTransition {
                        dest_index,
                        slot,
                    },
                );
            }
        }
        false
    }

    /// Vsyncs the streaming actor's state-2 chunk read keeps the CD queue
    /// busy on a departure to `request`'s scene: the chunk is raw TOC entry
    /// `define + 3` (`DAT_8007B768 + 3`), the fourth of the destination's
    /// extraction block, read at
    /// [`legaia_engine_field::scene_transition_actor::chunk_stream_vsyncs`].
    /// With it, the chunk's sectors. `0` for a destination the index cannot
    /// place.
    ///
    /// REF: FUN_80021934 (state 2 `0x800219BC`, states 1 / 3 `0x800219FC`)
    fn departure_chunk_read(
        &self,
        request: &legaia_engine_field::scene_transition_actor::HeldTransition,
    ) -> (u32, u16) {
        use legaia_engine_field::scene_transition_actor::{HeldTransition, chunk_stream_vsyncs};
        let name = match request {
            HeldTransition::Named(n, ..) => Some(n.clone()),
            HeldTransition::Portal(_, slot) => match self.world.world_map.entity_configs.get(usize::from(*slot)) {
                Some(
                    legaia_engine_field::world_map_entity_config::WorldMapEntityConfig::OverworldPortal {
                        scene_name,
                        ..
                    },
                ) => Some(scene_name.clone()),
                _ => None,
            },
        };
        name.and_then(|n| self.index.block_range_extraction(&n))
            .and_then(|(start, _)| self.index.entries().get(start as usize + 3))
            .map_or((0, 0), |e| {
                let sectors = u16::try_from(e.size_sectors).unwrap_or(u16::MAX);
                if !self.field_drive_seeks() {
                    return (chunk_stream_vsyncs(e.size_sectors), sectors);
                }
                // The head stands in the party's battle files, where the
                // field's pre-stage left it: `town01` -> `map01` reads its
                // `129` sectors in `77.1` vsyncs, `map01` -> `keikoku` its
                // `95` in `63.5`, against PCSX-Redux's `64.1` and `50.5`.
                const PRESTAGE_LBA: u32 = 29_000;
                let vsyncs = legaia_engine_battle_vm::battle_cd_drive::seeking_read_vsyncs_milli(
                    PRESTAGE_LBA,
                    242 + e.start_lba,
                    e.size_sectors,
                )
                .div_ceil(1000);
                (vsyncs, sectors)
            })
    }

    /// Whether the field init's poll finds the track word level with the
    /// loaded one: the door kept its music, or the entry slice parked the slot
    /// ([`legaia_engine_core::world::BGM_PARK_SENTINEL`]).
    fn door_polls_no_track(&self) -> bool {
        self.door_track_read == 0
            || self.world.audio.current_bgm == Some(legaia_engine_core::world::BGM_PARK_SENTINEL)
    }

    /// Arm the field MAIN INIT hold behind a committed door
    /// ([`legaia_engine_core::world::World::field_init_hold`]): the scene is
    /// loaded and nothing of it runs, under a black frame, for the vsyncs
    /// retail spends in game mode `0x02` loading it. The credits chain holds
    /// in every mode; an ordinary door only in the retail-faithful mode
    /// (`WorldToggles::skip_load_holds` off), where its length follows what
    /// the outgoing scene left (`departure`: the music it kept, the source it
    /// left open, its last frame's step) and the pack the destination
    /// streams.
    ///
    /// REF: FUN_801D6704 (the floor `0x801D7110..0x801D713C`, the BGM poll `0x801D72D4..0x801D731C`)
    pub(super) fn arm_door_field_init_hold(&mut self, departure: DoorDeparture) {
        let door = legaia_engine_system::mode_entry_init::DoorFieldInit {
            keeps_music: departure.keeps_music,
            source_open: departure.source_open,
            departure_step: departure.step,
            pack_read_vsyncs: self.entered_scene_pack_vsyncs(),
            pack_walk_cycles: self.entered_scene_pack_walk_cycles(),
            decode_steps: self.entered_scene_decode_steps(),
            // Loader B holds the field-menu overlay the outgoing scene's
            // world-map byte picked; the init reads the other one where the
            // door crosses a kingdom map's edge.
            // Behind a movie it holds neither: loader A's read of the player's
            // or the field's overlay marks loader B's as gone.
            // REF: FUN_80025BA0, FUN_8003EBE4 (0x8003EC44..0x8003EC48)
            overlay_swap: departure.movie
                || departure.world_map != self.world.party.scene_save_allowed,
            // The mode pass drops the pack's residency on every step to a
            // mode outside 2 / 3, a movie's among them.
            // REF: FUN_80016230 (0x80016398..0x800163B4)
            player_pack_read: std::mem::take(&mut self.world.player_pack_dropped)
                || departure.movie,
            player_pack_seek: self.door_player_pack_seek(departure.movie),
            field_overlay_read: departure.movie,
            block_read_vsyncs: self.entered_scene_block_vsyncs(),
            seeking: self.field_drive_seeks(),
            pcsx: self.battle_return_pcsx_reads(),
        };
        self.world.field_init_hold = legaia_engine_system::mode_entry_init::field_init_hold_vsyncs(
            self.world.audio.credits_latch,
            self.world.toggles.skip_load_holds,
            door,
        );
        self.world.field_init_hold_opens_frame = self.world.field_init_hold > 0;
        let (poll, side_band) =
            legaia_engine_system::mode_entry_init::door_poll_vsyncs(door.keeps_music, door.seeking);
        self.world.field_init_side_band = side_band;
        self.door_track_read = poll.saturating_sub(side_band);
        self.door_seek_poll =
            (door.seeking && !self.world.audio.credits_latch && self.world.field_init_hold > poll)
                .then_some(DoorSeekPoll {
                    left: poll,
                    keeps_music: door.keeps_music,
                    overlay_swap: door.overlay_swap,
                    bgm: None,
                });
        // An entry slice that ran with the commit and parked the side-band
        // slot leaves the poll nothing to read on that slot: one pass finds
        // the pair level, a vsync, and the init returns. The scripted scene
        // changes of the opening (`opdeene` -> `opstati` -> `opurud`) run their
        // slices here and park both slots: PCSX-Redux holds mode `2` for
        // `131` and `130` vsyncs behind step-`3` and step-`2` frames, the
        // counter zero and the floor and one vsync.
        // REF: FUN_801D6704 (0x801D72D4..0x801D7320), FUN_800243F0 (0x800244C0..0x800244F0)
        if self.world.field_init_hold > 0
            && !self.world.audio.credits_latch
            && self.door_seek_poll.is_none()
            && self.world.field_init_side_band_parked()
        {
            self.world.field_init_hold = self
                .world
                .field_init_hold
                .saturating_sub(side_band.saturating_sub(1));
            if self.door_polls_no_track() {
                self.world.note_idle_init_poll();
            }
        }
        if self.world.field_init_hold > 0 {
            self.world.park_load_install_cues();
        }
        // The init closes the field-BGM source after its floor, with the
        // poll's reads still to come, and ramps it down until then: the old
        // score is heard fading under the black, not cut at the door.
        // `korout` -> `kor` on PCSX-Redux: mode `2` on vsync 105, the
        // source's flag `0x20` up from 108 to 214, the source closed on 235
        // and mode `3` on 346.
        // REF: FUN_801D6704 (0x801D6AC0 the decrescendo, 0x801D7154..0x801D7170 the close)
        // The decrescendo follows the player pack's read where the init makes
        // one: a Door of Light's ramp starts `48` vsyncs into mode `2`.
        use legaia_engine_system::mode_entry_init as init;
        let ahead = init::door_player_pack_vsyncs(door);
        // The init reaches the decrescendo at its counter zero, the
        // departing frame's step and a vsync into mode `2`, and the flush
        // steps the volume on the vsync after: `korout` -> `kor` stores
        // mode `2` on vsync 105 behind a step-`2` frame, raises the flag
        // on 108 and reads `106` on 109.
        let zero = init::door_counter_zero_vsyncs(door);
        self.bgm_door_close = (!self.world.audio.credits_latch
            && !departure.keeps_music
            && departure.source_open
            && self.world.field_init_hold > poll)
            .then_some(DoorBgmClose {
                ramp_left: self
                    .world
                    .field_init_hold
                    .saturating_sub(ahead + zero + 1)
                    .max(poll + 1),
                close_left: poll,
                step: DoorBgmCloseStep::Waiting,
            });
    }

    /// The read of the player pack (PROT 0874's `51` sectors) in a door's init
    /// on a drive that takes time to seek, from the end of the scene's main
    /// entry, which the departure streamed last. `None` on PCSX-Redux's drive,
    /// and behind a movie, whose reads ahead of the pack are not timed on such
    /// a drive.
    // REF: FUN_801D6704, FUN_8001E890
    fn door_player_pack_seek(&self, movie: bool) -> Option<u32> {
        const PLAYER_PACK: u32 = 874;
        const PLAYER_PACK_SECTORS: u32 = 51;
        if movie || !self.field_drive_seeks() {
            return None;
        }
        let (start, _) = self
            .index
            .block_range_extraction(&self.world.active_scene_label)?;
        let (block, sectors) = self.entry_place(start + 3)?;
        Some(
            legaia_engine_battle_vm::battle_cd_drive::seeking_read_vsyncs_milli(
                block + sectors,
                self.entry_place(PLAYER_PACK)?.0,
                PLAYER_PACK_SECTORS,
            ),
        )
    }

    /// Whether the field's loads run on a drive that takes time to seek: a
    /// console's or Mednafen's timing (`WorldToggles::field_cd_timing`).
    fn field_drive_seeks(&self) -> bool {
        self.world.toggles.field_cd_timing
            != legaia_engine_battle_loop::frame_clock::CdTiming::PcsxRedux
    }

    /// What a door's field init is timed from, read off the outgoing scene
    /// before the destination loads over it.
    pub(super) fn door_departure(&self) -> DoorDeparture {
        DoorDeparture {
            keeps_music: self.world.keeps_audio_across_field_init(),
            source_open: self.world.field_bgm_source_open(),
            step: self.world.clock.frame_step,
            world_map: self.world.party.scene_save_allowed,
            movie: false,
        }
    }

    /// The LZS steps of the main entry of the scene just entered (the
    /// block's `+3`), which its field init's descriptor walk decodes.
    fn entered_scene_decode_steps(&self) -> u64 {
        self.index
            .block_range_extraction(&self.world.active_scene_label)
            .map_or(0, |(start, _)| self.main_entry_decode_steps(start + 3))
    }

    /// The read of the main entry of the scene just entered (the block's
    /// `+3`), where its field init makes it itself.
    // REF: FUN_80020118
    fn entered_scene_block_vsyncs(&self) -> u32 {
        self.index
            .block_range_extraction(&self.world.active_scene_label)
            .and_then(|(start, _)| self.index.entries().get(start as usize + 3))
            .map_or(0, |e| {
                legaia_engine_field::scene_transition_actor::chunk_stream_vsyncs(e.size_sectors)
            })
    }

    /// [`super::streamed_pack_read_vsyncs`] of the scene just entered.
    fn entered_scene_pack_vsyncs(&self) -> u32 {
        self.scene.as_ref().map_or(0, |scene| {
            super::streamed_pack_read_vsyncs(&self.index, scene)
        })
    }

    /// [`super::streamed_pack_walk_cycles`] of the scene just entered.
    fn entered_scene_pack_walk_cycles(&self) -> u64 {
        self.scene.as_ref().map_or(0, |scene| {
            super::streamed_pack_walk_cycles(&self.index, scene)
        })
    }

    /// Reload the scene-entry system script `P1[0]` over the resident field,
    /// as retail's MAIN INIT re-entry after a battle or a minigame does, with
    /// the field init's BGM window open for the starts it issues.
    fn rerun_scene_entry_script(&mut self, why: &str) {
        let entry_script = self
            .scene
            .as_ref()
            .and_then(|scene| scene.field_man_entry_script(&self.index).ok().flatten());
        if let Some((bytecode, pc0)) = entry_script {
            self.world.load_field_script_at(bytecode, pc0);
            self.world.open_battle_return_field_init();
            log::info!("field: {why} return re-ran the scene-entry script");
        }
    }

    /// What the field init of a battle's return reads for the scene in
    /// place ([`legaia_engine_system::mode_entry_init::BattleReturnReads`]):
    /// the main entry of its PROT block (the block's `+3`, the entry ahead
    /// of the pack's `+4`), its streamed pack, and whether the
    /// BGM poller latches the track (the fight ran on the field's score,
    /// battle sound set `-1`).
    // REF: FUN_800243F0 (`0x80024524..0x8002456C`)
    pub fn battle_return_reads(&self) -> legaia_engine_system::mode_entry_init::BattleReturnReads {
        let main = self
            .index
            .block_range_extraction(&self.world.active_scene_label)
            .map(|(start, _)| start + 3);
        legaia_engine_system::mode_entry_init::BattleReturnReads {
            block_read_vsyncs: self.entered_scene_block_vsyncs(),
            pack_read_vsyncs: self.entered_scene_pack_vsyncs(),
            track_latched: self.world.audio.sound_set_before_reset < 0,
            decode_steps: main.map_or(0, |idx| self.main_entry_decode_steps(idx)),
            pack_walk_cycles: self.entered_scene_pack_walk_cycles(),
            player_pack_read: false,
            departing_step: self.world.battle.departing_step,
            pcsx: self.battle_return_pcsx_reads(),
            seeking: self.battle_return_seeks(),
        }
    }

    /// The entry's and the pack's reads on PCSX-Redux; `None` where the index
    /// places no scene.
    fn battle_return_pcsx_reads(
        &self,
    ) -> Option<legaia_engine_system::mode_entry_init::PcsxReturnReads> {
        use legaia_engine_battle_vm::battle_cd_drive::pcsx_read_vsyncs_milli;
        let (start, _) = self
            .index
            .block_range_extraction(&self.world.active_scene_label)?;
        let read = |at: u32| {
            let entry = self.index.entries().get(at as usize)?;
            Some(pcsx_read_vsyncs_milli(entry.size_sectors))
        };
        Some(legaia_engine_system::mode_entry_init::PcsxReturnReads {
            block: read(start + 3)?,
            pack: if self.entered_scene_pack_vsyncs() > 0 {
                read(start + 4)?
            } else {
                0
            },
        })
    }

    /// The same reads as a drive that takes time to seek runs them, one from
    /// where the last left the head; `None` on PCSX-Redux's timing
    /// (`WorldToggles::field_cd_timing`) and where the index places no scene.
    ///
    /// The head opens on the scene's own block: the battle's teardown reads the
    /// staging chunk there under the results hold (`965` to `1075` on `town0b`,
    /// `3517` to `3632` on `map01`).
    // REF: FUN_801D6704 (the reads' order), FUN_800243F0 (the poller's two)
    fn battle_return_seeks(
        &self,
    ) -> Option<legaia_engine_system::mode_entry_init::SeekingReturnReads> {
        use legaia_engine_battle_vm::battle_cd_drive::seeking_read_vsyncs_milli;
        use legaia_engine_system::mode_entry_init as init;
        /// The sound restore's two entries and their reads, in sectors.
        const RESTORE: (u32, u32) = (876, 110);
        const RESTORE_TAIL: (u32, u32) = (900, 5);
        /// The field overlay, PROT 0897.
        const OVERLAY: (u32, u32) = (897, 74);
        if !self.field_drive_seeks() {
            return None;
        }
        let (start, _) = self
            .index
            .block_range_extraction(&self.world.active_scene_label)?;
        let place = |idx: u32| self.entry_place(idx);
        let (block, block_sectors) = place(start + 3)?;
        let mut head = block + block_sectors;
        let mut read = |lba: u32, sectors: u32| {
            let t = seeking_read_vsyncs_milli(head, lba, sectors);
            head = lba + sectors;
            t
        };
        let overlay = read(place(OVERLAY.0)?.0, OVERLAY.1);
        let main = read(block, block_sectors);
        let fixed = read(place(start)?.0, FIXED_SECTORS);
        let pack = if self.entered_scene_pack_vsyncs() > 0 {
            let (lba, sectors) = place(start + 4)?;
            read(lba, sectors)
        } else {
            0
        };
        let restore = read(place(RESTORE.0)?.0, RESTORE.1);
        let restore_tail = read(place(RESTORE_TAIL.0)?.0, RESTORE_TAIL.1);
        let track = if self.world.audio.sound_set_before_reset < 0 {
            0
        } else {
            read(place(self.poller_track_entry()?)?.0, POLLER_SECTORS)
        };
        let bank = self
            .world
            .side_band_bank()
            .or_else(|| {
                legaia_engine_core::world::side_band_bank_for_request(
                    legaia_engine_core::world::FIELD_INIT_SIDE_BAND_REQUEST,
                )
            })?
            .prot_entry;
        Some(init::SeekingReturnReads {
            overlay,
            player_pack: 0,
            block: main,
            fixed,
            pack,
            restore,
            restore_tail,
            track,
            side_band: read(place(bank)?.0, POLLER_SECTORS),
        })
    }

    /// Where PROT entry `idx` opens on the disc, and its sectors.
    pub(super) fn entry_place(&self, idx: u32) -> Option<(u32, u32)> {
        /// Where `PROT.DAT` opens on the disc.
        const PROT_LBA: u32 = 242;
        let e = self.index.entries().get(idx as usize)?;
        Some((PROT_LBA + e.start_lba, e.size_sectors))
    }

    /// The PROT entry the BGM poller streams for the scene's track word; a
    /// scene-local id streams the pool's fallback track.
    fn poller_track_entry(&self) -> Option<u32> {
        use legaia_engine_system::music_labels::prot_entry_for_bgm_id;
        self.world
            .audio
            .current_bgm
            .and_then(prot_entry_for_bgm_id)
            .or_else(|| prot_entry_for_bgm_id(super::SCENE_LOCAL_BGM_FALLBACK_ID))
    }

    /// The reads of a door's poll loop on a drive that takes time to seek,
    /// each from where the last left the head
    /// ([`legaia_engine_system::mode_entry_init::SeekingDoorPoll`]). The entry
    /// slice has run, so the two words name what the poller streams.
    ///
    /// `swap`: the door read the other field-menu overlay last
    /// (`DoorFieldInit::overlay_swap`); otherwise the head stands behind the
    /// scene's pack, or behind the fixed read of a scene that streams none.
    // REF: FUN_801D6704 (0x801D72D4..0x801D7320), FUN_800243F0
    fn door_poll_seeks(
        &self,
        keeps_music: bool,
        swap: bool,
    ) -> Option<legaia_engine_system::mode_entry_init::SeekingDoorPoll> {
        use legaia_engine_battle_vm::battle_cd_drive::seeking_read_vsyncs_milli;
        let mut head = self.door_poll_head(swap)?;
        let mut read = |lba: u32, sectors: u32| {
            let t = seeking_read_vsyncs_milli(head, lba, sectors);
            head = lba + sectors;
            t
        };
        let latched = keeps_music
            || self.world.audio.current_bgm == Some(legaia_engine_core::world::BGM_PARK_SENTINEL);
        let track = if latched {
            0
        } else {
            read(
                self.entry_place(self.poller_track_entry()?)?.0,
                POLLER_SECTORS,
            )
        };
        let side_band = if self.world.field_init_side_band_parked() {
            0
        } else {
            use legaia_engine_core::world as w;
            let (requested, _) = self.world.side_band_pair();
            let bank = w::side_band_bank_for_request(requested)
                .or_else(|| w::side_band_bank_for_request(w::FIELD_INIT_SIDE_BAND_REQUEST))?;
            let (lba, sectors) = self.entry_place(bank.prot_entry)?;
            if bank.slot == 6 {
                read(lba, SLOT6_FIRST_SECTORS)
                    + read(
                        lba + SLOT6_FIRST_SECTORS,
                        sectors.saturating_sub(SLOT6_FIRST_SECTORS),
                    )
            } else {
                read(lba, POLLER_SECTORS)
            }
        };
        Some(legaia_engine_system::mode_entry_init::SeekingDoorPoll { track, side_band })
    }

    /// Where the loads ahead of a door's poll leave the head.
    // REF: FUN_801D6704 (0x801D6A64..0x801D70E8), FUN_80025BA0
    fn door_poll_head(&self, swap: bool) -> Option<u32> {
        /// The field-menu overlays, PROT 0900 and 0901, `5` sectors each.
        const MENU_OVERLAY: u32 = 900;
        if swap {
            let (lba, sectors) = self.entry_place(MENU_OVERLAY)?;
            return Some(lba + sectors);
        }
        let (start, _) = self
            .index
            .block_range_extraction(&self.world.active_scene_label)?;
        if self.entered_scene_pack_vsyncs() > 0 {
            let (lba, sectors) = self.entry_place(start + 4)?;
            Some(lba + sectors)
        } else {
            Some(self.entry_place(start)?.0 + FIXED_SECTORS)
        }
    }

    /// The ending theme's three reads on the same drive: the score, the
    /// bank's first part and its rest.
    // REF: FUN_801D6704 (0x801D71A0..0x801D72CC)
    fn ending_theme_seeks(&self, swap: bool) -> Option<[u32; 3]> {
        use legaia_engine_battle_vm::battle_cd_drive::seeking_read_vsyncs_milli;
        use legaia_engine_system::mode_entry_init::FIELD_BGM_TWO_PART_STREAMS;
        /// `0x39800` bytes.
        const PART_SECTORS: u32 = 115;
        let head = self.door_poll_head(swap)?;
        let [score, bank] = FIELD_BGM_TWO_PART_STREAMS;
        let score = self.entry_place(score - 2)?.0;
        let (bank, bank_sectors) = self.entry_place(bank - 2)?;
        Some([
            seeking_read_vsyncs_milli(head, score, PART_SECTORS),
            seeking_read_vsyncs_milli(score + PART_SECTORS, bank, PART_SECTORS),
            seeking_read_vsyncs_milli(
                bank + PART_SECTORS,
                bank + PART_SECTORS,
                bank_sectors.saturating_sub(PART_SECTORS),
            ),
        ])
    }

    /// A door's poll loop on a drive that takes time to seek. How long its
    /// reads take depends on which track and bank the entry slice names, so
    /// the slice runs as the loop opens, where retail's has run, and the hold
    /// is taken from the drive's law. The slice's start waits for the end of
    /// the track's read.
    // REF: FUN_801D6704 (0x801D7198..0x801D7320), FUN_8003AB2C
    fn step_door_seek_poll(&mut self) {
        use legaia_engine_field::field_events::FieldEvent;
        use legaia_engine_system::mode_entry_init as init;
        let hold = self.world.field_init_hold;
        let Some(poll) = self.door_seek_poll.as_mut() else {
            return;
        };
        if let Some(bgm) = poll.bgm.as_mut() {
            if init::field_init_track_settled(hold, self.world.field_init_side_band) {
                let bgm = std::mem::take(bgm);
                self.door_seek_poll = None;
                self.world.pending_field_events.splice(0..0, bgm);
            }
            return;
        }
        if hold > poll.left {
            return;
        }
        let (keeps_music, swap) = (poll.keeps_music, poll.overlay_swap);
        let mut bgm = Vec::new();
        if self.world.run_install_slice_in_load() {
            self.settle_kept_source_starts();
            // As in the tick's own arm: a record the slice spawns takes its
            // first slice on the field's first frame.
            self.install_pending_record_spawns(false);
            let (starts, rest) = std::mem::take(&mut self.world.pending_field_events)
                .into_iter()
                .partition(|e| matches!(e, FieldEvent::Bgm { .. }));
            self.world.pending_field_events = rest;
            bgm = starts;
        }
        let vsyncs = if self.world.audio.credits_latch {
            self.ending_theme_seeks(swap)
                .map(|reads| (init::seeking_ending_theme_vsyncs(reads), 1))
        } else {
            self.door_poll_seeks(keeps_music, swap)
                .map(init::SeekingDoorPoll::vsyncs)
        };
        if let Some((left, behind)) = vsyncs {
            self.world.field_init_hold = left;
            self.world.field_init_side_band = behind;
            if let Some(close) = self.bgm_door_close.as_mut() {
                close.close_left = left;
            }
        }
        if !self.world.audio.credits_latch
            && self.world.field_init_side_band_parked()
            && self.door_polls_no_track()
        {
            self.world.note_idle_init_poll();
        }
        if let Some(poll) = self.door_seek_poll.as_mut() {
            poll.bgm = Some(bgm);
        }
    }

    /// [`super::main_entry_decode_steps`] of PROT entry `idx`.
    fn main_entry_decode_steps(&self, idx: u32) -> u64 {
        super::main_entry_decode_steps(&self.index, idx)
    }

    /// Arm the field MAIN INIT hold of a battle's return to the field, in the
    /// retail-faithful mode only: the init's reads, one after another
    /// ([`legaia_engine_system::mode_entry_init::battle_return_hold_vsyncs`]).
    ///
    /// REF: FUN_801D6704 (the return arm, `_DAT_8007B8B8 == 2`)
    fn arm_battle_return_field_init_hold(&mut self) {
        self.world.field_init_hold =
            legaia_engine_system::mode_entry_init::battle_return_hold_vsyncs(
                self.world.toggles.skip_load_holds,
                self.battle_return_reads(),
            );
        self.world.field_init_side_band =
            legaia_engine_system::mode_entry_init::battle_return_side_band_vsyncs(
                self.battle_return_reads(),
            );
        // The return's init is the door's routine on its `== 2` arm, and it
        // returns into the main loop's field frame as the door's does.
        self.world.field_init_hold_opens_frame = self.world.field_init_hold > 0;
        self.bgm_battle_return = None;
        // A fight under sound set `-1` ran on the field's source, and the
        // return word skips that source's close (`0x801D6A5C`): the event's
        // score plays on through the load.
        self.bgm_return_kept_source =
            !self.world.owes_battle_return_bgm() && self.world.field_bgm_source_open();
        if self.world.field_init_hold > 0 {
            let events = self.world.take_battle_return_bgm();
            self.bgm_battle_return = (!events.is_empty()).then(|| BattleReturnBgm {
                ramp_left: Some(
                    legaia_engine_system::mode_entry_init::battle_return_ramp_left_vsyncs(
                        self.battle_return_reads(),
                    ),
                ),
                events,
            });
        }
    }

    /// Reduce the starts of a return's install slice to the word the init's
    /// poller reads, where the return left the field's source sounding
    /// ([`keep_last_start`]). A park keeps that source, under the park word.
    fn settle_kept_source_starts(&mut self) {
        if std::mem::take(&mut self.bgm_return_kept_source)
            && keep_last_start(&mut self.world.pending_field_events)
                == Some(legaia_engine_core::world::BGM_PARK_SENTINEL)
        {
            self.world.audio.bgm_parked_over_track = true;
        }
    }

    /// The field MAIN INIT of the way back from a minigame: its music in both
    /// modes, its load in the retail-faithful one. The return warp
    /// `FUN_80026018` latches mode `2` with the field-entry word at `2`, so it
    /// is the battle return's init ([`Self::arm_battle_return_field_init_hold`])
    /// with the player pack to read as well, and the minigame's score, on the
    /// source a battle's plays from (`0x8007056C`), leaves as the battle score
    /// does.
    ///
    /// The entry script's install slice runs here rather than at the track's
    /// attach, because it decides what the poller reads: `koin1`'s and
    /// `koin3`'s park the track word, and a parked word is latched with no
    /// read (`0x8002454C..0x80024560`). The warp arm does not close the field
    /// source (`0x801D6A68`), so the slot machine, which plays under the
    /// casino's own track, comes back with that track still sounding.
    ///
    /// REF: FUN_80026018, FUN_801D6704 (the return arm), FUN_800243F0
    fn open_minigame_return_field_init(&mut self) {
        use legaia_engine_field::field_events::FieldEvent;
        use legaia_engine_system::mode_entry_init as init;
        self.world.player_pack_dropped = false;
        let take_bgm = |events: &mut Vec<FieldEvent>| -> Vec<FieldEvent> {
            let (bgm, rest) = std::mem::take(events)
                .into_iter()
                .partition(|e| matches!(e, FieldEvent::Bgm { .. }));
            *events = rest;
            bgm
        };
        // The scene's track, queued by `World::restore_minigame_bgm` where the
        // minigame displaced it.
        let mut events = take_bgm(&mut self.world.pending_field_events);
        let displaced = !events.is_empty();
        // The ramp reads the sound set ahead of the entry script.
        // REF: FUN_801D6704 (`0x801D6B44..0x801D6B80`)
        let ramps = displaced && self.world.audio.sound_set_before_reset >= 0;
        self.world.run_install_slice_in_load();
        self.install_pending_record_spawns(false);
        let mut slice = take_bgm(&mut self.world.pending_field_events);
        // The poller runs behind the slice and reads the last word only.
        let parked =
            keep_last_start(&mut slice) == Some(legaia_engine_core::world::BGM_PARK_SENTINEL);
        // The park is all the poller reads, so the scene's track never starts,
        // and nothing closes the minigame's score: the poller's stage 4 is
        // what closes its source (`0x8002474C..0x80024760`), on the next
        // track's walk. Under the held load the score ramps down in its own
        // time, past the load's end; without the load it is stopped here.
        if parked && displaced {
            events.clear();
            if self.world.toggles.skip_load_holds {
                events.push(FieldEvent::Bgm {
                    text_id: 0,
                    sub_op: legaia_engine_core::world::BGM_SUB_OP_ENGINE_STOP,
                });
            }
        }
        events.extend(slice);
        if self.world.toggles.skip_load_holds {
            self.world.pending_field_events.extend(events);
            return;
        }
        let mut reads = self.battle_return_reads();
        reads.track_latched |= parked;
        reads.player_pack_read = true;
        if let Some(drive) = reads.seeking.as_mut() {
            drive.player_pack = self.player_pack_seeking_read();
            if parked {
                drive.track = 0;
            }
        }
        let side_band = init::battle_return_side_band_vsyncs(reads);
        let parked_side_band = self.world.field_init_side_band_parked();
        self.world.field_init_side_band = side_band;
        self.world.field_init_hold = init::battle_return_hold_vsyncs(false, reads);
        if parked_side_band {
            self.world.field_init_hold = self
                .world
                .field_init_hold
                .saturating_sub(side_band.saturating_sub(1));
        }
        self.world.field_init_hold_opens_frame = self.world.field_init_hold > 0;
        log::info!(
            "minigame return: field init holds {} vsyncs (track {}, player pack read)",
            self.world.field_init_hold,
            if reads.track_latched {
                "latched"
            } else {
                "read"
            },
        );
        self.bgm_battle_return = (!events.is_empty()).then(|| BattleReturnBgm {
            ramp_left: ramps.then(|| init::battle_return_ramp_left_vsyncs(reads)),
            events,
        });
    }

    /// The player pack's read (PROT 0874, `51` sectors) behind the field
    /// overlay's on a drive that takes time to seek, in thousandths of a vsync.
    // REF: FUN_8001E890
    fn player_pack_seeking_read(&self) -> u32 {
        const PROT_LBA: u32 = 242;
        let place = |idx: usize| {
            self.index
                .entries()
                .get(idx)
                .map(|e| PROT_LBA + e.start_lba)
        };
        let (Some(overlay), Some(pack)) = (place(897), place(874)) else {
            return 0;
        };
        legaia_engine_battle_vm::battle_cd_drive::seeking_read_vsyncs_milli(overlay + 74, pack, 51)
    }

    /// The battle score's way out of a held battle return, on the hold's
    /// clock: it plays on at full while the scene's main entry reads, ramps
    /// down under the rest of the load, and closes as the poller attaches the
    /// field's track, a side-band read ahead of the first field frame.
    ///
    /// Vsyncs from mode `2` on PCSX-Redux: `teien` ramps from `121`, attaches
    /// at `251` and shows the field at `306`; `town0b` `151`, `368` and `424`.
    ///
    // PORT: FUN_801D6704 (`0x801D6B30..0x801D6B80`, the ramp; `0x801D72D4..0x801D7320`, the poll)
    fn step_battle_return_bgm(&mut self) {
        use legaia_engine_system::mode_entry_init as init;
        let hold = self.world.field_init_hold;
        let Some(ret) = self.bgm_battle_return.as_mut() else {
            return;
        };
        if ret.ramp_left.is_some_and(|at| hold <= at) {
            ret.ramp_left = None;
            self.world.pending_field_events.push(
                legaia_engine_field::field_events::FieldEvent::Bgm {
                    text_id: init::BATTLE_RETURN_DECRESCENDO_TICKS as u16,
                    sub_op: legaia_engine_core::world::BGM_SUB_OP_ENGINE_DECRESCENDO,
                },
            );
        }
        // The score is down to `1` here, so the close ahead of the start takes
        // no fade of its own (`BgmDirector::close_field_source`).
        if init::field_init_track_settled(hold, self.world.field_init_side_band)
            && let Some(ret) = self.bgm_battle_return.take()
        {
            self.world.pending_field_events.extend(ret.events);
        }
    }

    /// Run the record of the overworld entrance at entity `slot` as a script
    /// when it plays a scene before its `0x3F`
    /// ([`legaia_engine_field::man_field_scripts::RecordPathTrace::staged`]).
    /// Returns `true` when the record has the crossing in hand: its own scene
    /// change leaves the overworld.
    ///
    /// Retail runs every entrance record from the tile's crossing
    /// (`FUN_801D1EC4` -> `FUN_8003BDE0`). The entity SM keeps the plain ones,
    /// which run to their `0x3F` inside the crossing pass; `map03`'s P2[13]
    /// first plays the Soren's take-off, filmed at its door.
    // REF: FUN_801D1EC4, FUN_8003BDE0
    fn play_staged_entrance_record(&mut self, slot: u8) -> bool {
        let Some(
            legaia_engine_field::world_map_entity_config::WorldMapEntityConfig::OverworldPortal {
                record,
                object: false,
                ..
            },
        ) = self.world.world_map.entity_configs.get(usize::from(slot))
        else {
            return false;
        };
        let record = usize::from(*record);
        let Some(man) = self.field_man_cache.clone() else {
            return false;
        };
        let Ok(mf) = legaia_scene_formats::man_section::parse(&man) else {
            return false;
        };
        let staged = legaia_engine_field::man_field_scripts::partition2_record_path_trace(
            &mf,
            &man,
            record,
            &|idx| self.world.system_flag_test(idx),
        )
        .is_some_and(|t| t.staged);
        if !staged {
            return false;
        }
        // The record itself, still playing over the tile that started it.
        if self.world.cutscene_timeline_active() {
            return true;
        }
        if !self.world.install_gated_p2_record(&mf, &man, record) {
            return false;
        }
        if let Some(tl) = self.world.cutscene.timeline.as_mut() {
            tl.tile_dispatch_spawn = true;
        }
        if self.world.clock.game_tick_fired {
            self.world.step_walk_on_first_slice();
        }
        log::info!("world-map: entrance record P2[{record}] plays ahead of its scene change");
        true
    }

    /// The exit fade of the overworld entrance at entity `slot`, on the
    /// crossing frame.
    ///
    /// Retail spawns the entrance's record on the crossing pass and the
    /// record runs straight through to its `0x3F` in that same pass: its flag
    /// writes, its op-`0x34` sub-0 fade (`34 05 FF FF FF 41 00` on `map01`
    /// `P2[0]` / `P2[5]`) and the scene-change packet. A per-vsync film of a
    /// retail `map01` -> `town0c` crossing has the tween's actor installed at
    /// `_DAT_8007B62C` on the vsync the player lands on the trigger tile (its
    /// first wash is the next pass's), the screen black 33 vsyncs later and MAIN INIT 77 vsyncs after the
    /// crossing (`scripts/pcsx-redux/autorun_entrance_film.lua`). The entity
    /// SM keeps only the `0x3F`, so the fade is read off the record's path
    /// here and run as the field VM's arm would run it.
    // REF: FUN_801DE840 (op 0x34 sub-0 arm 0x801DFCD4), FUN_8003BDE0
    fn run_portal_exit_fade(&mut self, slot: u8) {
        let Some(
            legaia_engine_field::world_map_entity_config::WorldMapEntityConfig::OverworldPortal {
                record,
                object,
                ..
            },
        ) = self.world.world_map.entity_configs.get(usize::from(slot))
        else {
            return;
        };
        let (record, object) = (usize::from(*record), *object);
        let Some(man) = self.field_man_cache.clone() else {
            return;
        };
        let Ok(mf) = legaia_scene_formats::man_section::parse(&man) else {
            return;
        };
        let flag = |idx| self.world.system_flag_test(idx);
        let trace = if object {
            legaia_engine_field::man_field_scripts::flat_record_path_trace(&mf, &man, record, &flag)
        } else {
            legaia_engine_field::man_field_scripts::partition2_record_path_trace(
                &mf, &man, record, &flag,
            )
        };
        let Some(trace) = trace.filter(|t| {
            matches!(
                t.end,
                legaia_engine_field::man_field_scripts::RecordPathEnd::SceneChange(_)
            )
        }) else {
            return;
        };
        // The fade the `0x3F` follows. Every simple entrance record carries
        // exactly one (`flags, B1 F8 13, 34 .., 3F`); a story record that
        // fades and waits along the way is not stepped here, so only the
        // exit fade is replayed rather than its waits' worth collapsed into
        // one frame.
        if let Some(&(op0, rgb, intensity)) = trace.fades.last() {
            // The record is the node the crossing just appended, so nothing
            // stands behind it on the walk and the tween it links takes its
            // first tick on the next pass: a breakpoint film of a walk from
            // `map01` into `town0c` spawns the record at vsync `59`
            // (`0x8003BDF0`), runs the op there (`0x801DFCD4`) and pushes the
            // first wash at `62` (`0x801DDE24`).
            // REF: FUN_8002519C, FUN_801DE2B0
            let nested = std::mem::replace(&mut self.world.field_vm.in_spawned_record_slice, true);
            self.world.run_screen_effect_colour(op0, rgb, intensity);
            self.world.field_vm.in_spawned_record_slice = nested;
        }
    }

    /// Field-VM op-`0x44` SPAWN_RECORD: resolve each queued request against
    /// the current scene MAN and install the partition-2 record as a
    /// spawned context (retail FUN_8003BDE0 runs every spawned record as
    /// an independent field-VM context). Cutscene-class spawns - the
    /// opening chain's opstati / opurud entry scripts launching their
    /// prologue records - install as THE modal cutscene timeline (cutscene
    /// camera + locomotion lock + the chain's beat sequencing); an
    /// ordinary scene's mid-play helper spawn installs as a concurrent
    /// helper context that leaves the camera alone but, like the timeline,
    /// holds the pad while it runs (`World::script_context_engages_player`).
    /// `spawn_pass` runs a helper's first slice in the spawning frame's
    /// actor walk ([`legaia_engine_core::world::World::step_last_helper_in_spawn_pass`]).
    fn install_pending_record_spawns(&mut self, spawn_pass: bool) {
        let pending_spawns = std::mem::take(&mut self.world.field_vm.pending_record_spawns);
        let late_spawns = std::mem::take(&mut self.world.field_vm.late_record_spawns);
        let load_spawns = std::mem::take(&mut self.world.field_vm.load_record_spawns);
        if !pending_spawns.is_empty()
            && let Some(Ok(Some(man_bytes))) = self
                .scene
                .as_ref()
                .map(|s| s.field_man_payload(&self.index))
            && let Ok(man_file) = legaia_scene_formats::man_section::parse(&man_bytes)
        {
            for global_index in pending_spawns {
                if self.world.cutscene.opening_chain_active {
                    // Opening-chain sequencing: one modal beat at a time. A
                    // request issued while a beat still plays is dropped -
                    // the retail opening never issues one - preserving the
                    // chain's install-at-scene-entry cadence.
                    if !self.world.cutscene_timeline_active()
                        && self
                            .world
                            .install_spawned_record(&man_file, &man_bytes, global_index)
                    {
                        if let Some(tl) = self.world.cutscene.timeline.as_mut() {
                            tl.ahead_of_emitter = load_spawns.contains(&global_index);
                        }
                        log::info!(
                            "opening: op-0x44 spawned P2 record (global index {global_index}) as the cutscene timeline",
                        );
                    }
                } else if self.world.install_spawned_helper_record(
                    &man_file,
                    &man_bytes,
                    global_index,
                ) {
                    // The spawner held the player, and the spawn's share of
                    // the runner's depth keeps it held past the spawner's
                    // end: the record holds the player from here.
                    // REF: FUN_8003BDE0 (0x8003C0C0..0x8003C0CC)
                    if let Some(tl) = self.world.field_vm.helper_contexts.last_mut() {
                        tl.held_from_install = true;
                        tl.ahead_of_emitter = load_spawns.contains(&global_index);
                        tl.waits_next_walk = spawn_pass && late_spawns.contains(&global_index);
                    }
                    if spawn_pass && !late_spawns.contains(&global_index) {
                        self.world.step_last_helper_in_spawn_pass();
                    }
                    log::info!(
                        "field: op-0x44 spawned P2 record (global index {global_index}) as a concurrent helper context",
                    );
                }
            }
        }
    }

    /// One frame: tick the world, materialize any actor-spawn requests
    /// queued by the field VM's `0x4C 0x80` opcode, then process any
    /// pending `scene_transition(map_id)` request. Returns the
    /// [`SceneTickEvent`] describing what happened.
    ///
    /// A transition whose resolved scene is an overworld scene
    /// ([`is_world_map_scene`]) routes through [`Self::enter_world_map_scene`]
    /// (world-map mode + region table) instead of the plain field path, so the
    /// boot/transition path seeds the overworld the same way the explicit
    /// `--world-map` entry does.
    pub fn tick(&mut self) -> Result<SceneTickEvent> {
        self.price_owed_bgm_install()?;
        // A New Game's title `LaunchFade` / `LaunchGame` frames, then its
        // field MAIN INIT: black, with nothing of the opening running.
        // REF: FUN_801DD35C (LaunchFade arm 0x801DF8D0)
        if let Some(fade) = self.world.launch_fade.as_mut() {
            let input = &self.world.input;
            let edge = legaia_engine_system::pad::retail_packed(input.pad() & !input.pad_prev());
            if fade.step(1, edge) {
                self.world.launch_fade = None;
                self.world.field_init_hold =
                    legaia_engine_system::mode_entry_init::new_game_field_init_hold_vsyncs(
                        self.world.toggles.skip_load_holds,
                    );
                // The init returns into the field's first frame, as a door's
                // does (`World::open_game_frame_after_field_init`).
                self.world.field_init_hold_opens_frame = self.world.field_init_hold > 0;
            }
            return Ok(SceneTickEvent::Stepped);
        }
        // A field MAIN INIT hold under the credits latch: the scene is loaded
        // and none of it runs until the load retail spends in mode `0x02` is
        // over. The audio keeps time on its own clock, as the console's
        // sequencer interrupt does.
        // REF: FUN_801D6704 (the init, `0x801D72D4..0x801D7484`)
        if self.world.field_init_hold > 0 {
            let dt = self
                .world
                .clock
                .display_frame_step
                .clamp(1, u16::from(u8::MAX));
            self.world.field_init_hold = self.world.field_init_hold.saturating_sub(dt);
            self.world.run_score_fade(dt);
            self.step_battle_return_bgm();
            self.step_door_seek_poll();
            let latched = self.world.audio.credits_latch;
            // The entry script's install slice runs inside the init, and the
            // track it starts is read and attached ahead of the side-band
            // bank's read: the new scene's music plays under the last of the
            // black. The credits chain's init polls no track, and its slice
            // names none.
            if self.world.field_init_hold_opens_frame
                && legaia_engine_system::mode_entry_init::field_init_track_settled(
                    self.world.field_init_hold,
                    self.world.field_init_side_band,
                )
                && self.world.run_install_slice_in_load()
            {
                self.settle_kept_source_starts();
                // The slice that names the ending theme takes the init past
                // the poll loop and through the theme's own reads.
                // REF: FUN_801D6704 (0x801D7198..0x801D72D0)
                if !latched && self.world.audio.credits_latch {
                    self.world.field_init_hold =
                        legaia_engine_system::mode_entry_init::ending_theme_hold_vsyncs(
                            self.world.field_init_hold,
                            self.world.field_init_side_band,
                            self.door_track_read,
                        );
                }
                // A record the slice spawns is on the actor list when the
                // field's first frame walks it, and that walk is its first
                // slice: the init runs the slice from the MAN loader, with
                // no actor walk to reach the record in the spawning pass.
                // Stepped here, the credits record ran its teleport and
                // first walk step under the black, and its op `0x46` landed
                // ahead of the slice's parked words, which then took it back
                // on the first frame (`map01`: the overworld's narrow window
                // in place of the record's wide one).
                // REF: FUN_801D6704, FUN_8003AB2C, FUN_8002519C
                self.install_pending_record_spawns(false);
                // The rest of the hold is the poll's side-band read. A slice
                // that parked the slot leaves the pair level after one pass,
                // so the init reads nothing and returns at once: the
                // opening's three scenes, each of which parks both slots.
                // REF: FUN_801D6704 (0x801D72D4..0x801D7320), FUN_800243F0 (0x800244C0..0x800244F0)
                if !self.world.audio.credits_latch && self.world.field_init_side_band_parked() {
                    self.world.field_init_hold = 0;
                    if self.door_polls_no_track() {
                        self.world.note_idle_init_poll();
                    }
                } else if !self.world.audio.credits_latch && self.world.field_init_side_band_slot6()
                {
                    use legaia_engine_system::mode_entry_init as init;
                    self.world.field_init_hold += init::DOOR_FIELD_INIT_SLOT6_READ_VSYNCS
                        - init::DOOR_FIELD_INIT_SIDE_BAND_READ_VSYNCS;
                }
            }
            if self.world.field_init_hold == 0
                && std::mem::take(&mut self.world.field_init_hold_opens_frame)
            {
                self.world.open_game_frame_after_field_init();
            }
            return Ok(SceneTickEvent::Stepped);
        }
        // A hold dropped from outside (a card load, a picked scene) takes the
        // return's commands with it; one that ran out has handed them over.
        self.bgm_battle_return = None;
        self.door_seek_poll = None;
        self.world.release_load_slice_queues();
        let was_battle = matches!(self.world.mode, legaia_engine_mode::mode::SceneMode::Battle);
        // The pass the previous tick opened closes on the census of the frame
        // it drew: the tick, then its frame tail, then the draw. Retail prices
        // a frame from one `VSync` return to the next (`FUN_800173BC`), so its
        // cost holds everything the frame's draw links, the parts the
        // effect-script walk (`FUN_801DEA50`, from the anim tick) and the hit
        // bursts seated ahead of the draw tick `FUN_800480D8` among them. The
        // port seats those in the frame tail (`World::step_world_frame_tail`),
        // after this tick returns, so a census taken here behind the world's
        // tick missed them on the pass that spawned them and priced it on the
        // pass before's effects.
        if was_battle && self.world.battle.pass_close_deferred {
            self.refresh_battle_link_census();
            self.world.close_pass_after_census();
            self.world.reprice_opening_pass_on_census();
        } else if was_battle && self.world.battle.reprice_opening_pass {
            // A film whose gate frame has a vsync left opens its next frame
            // on this tick: the gate's pass is priced again ahead of it, or
            // that frame runs on the step of the lead-in's table price.
            self.refresh_battle_link_census();
            self.world.reprice_opening_pass_on_census();
        }
        // A pass the census prices closes behind the census of its frame
        // (`World::close_pass_after_census`).
        self.world.battle.pass_close_after_census = self.world.toggles.battle_poly_frame_cost;
        self.refresh_battle_prestage_plan();
        self.seat_walk_on_spawn_tiles();
        // A record an opening scene's load spawned (`World::pre_run_entry_script`)
        // is on the actor list when the field's first frame walks it, so its
        // first slice is that frame's. Installed behind the tick, `opstati`'s
        // record armed its opening glide a vsync late, and the glide ran a
        // step behind retail's to its end.
        // REF: FUN_8003AB2C, FUN_8002519C
        if self.world.cutscene.opening_chain_active
            && !self.world.field_vm.pending_record_spawns.is_empty()
        {
            self.install_pending_record_spawns(false);
        }
        let _ = self.world.tick();
        self.measure_fog_volume_light();
        // The arena hub's screens run every tick, including the ones after a
        // leg has closed; its hand-off arms the next leg's drain below.
        self.world.tick_muscle_hub();
        self.ensure_card_portraits();
        if matches!(self.world.mode, legaia_engine_mode::mode::SceneMode::Battle) {
            if !was_battle || self.world.audio.battle_sfx_bank.is_none() {
                self.install_battle_sfx_bank();
            }
            // The stage loader's read of the region's stage stream.
            // REF: FUN_800513F0
            if !was_battle
                && let Some(e) = self
                    .battle_stage_entry()
                    .and_then(|idx| self.index.entries().get(idx as usize))
            {
                self.world.arm_battle_load((e.start_lba, e.size_sectors));
            }
            self.install_battle_monster_action_clips();
            self.ensure_battle_party_forms();
            // A pass this tick opened waits for its frame's census at the
            // head of the next tick (above); a held tick's census is the
            // frame it holds.
            if !self.world.battle.pass_close_deferred {
                self.refresh_battle_link_census();
                self.world.close_pass_after_census();
                self.world.reprice_opening_pass_on_census();
            }
        } else {
            self.world.close_pass_after_census();
            self.battle_party_forms = None;
            self.battle_link = None;
        }
        // Post-battle field return: retail re-enters the field scene after a
        // battle (game-mode battle -> field reload), which re-runs the
        // scene-entry system script `P1[0]` from the MAN - the "P2 timeline
        // re-scan". That re-run is how a post-battle beat record spawns:
        // rikuroa's `P1[0]` tests the battle-staged marker `0x289` and issues
        // the op-`0x44` spawn of the post-victory record `P2[50]` (C1-gated on
        // `0x142`, the self-latching one-shot), whose own script bytes SET the
        // gate flag. The engine keeps the world state in place across the
        // battle, so the re-entry's script side is reproduced by reloading the
        // entry script here.
        // REF: FUN_8003ab2c (system-script rebuild on field entry)
        // An overworld is a field scene to the init: `map01`'s entry script
        // sets the sky's clear colour and the camera's vertical offset, which
        // the same init has just put back to black and `0`.
        if was_battle
            && matches!(
                self.world.mode,
                legaia_engine_mode::mode::SceneMode::Field
                    | legaia_engine_mode::mode::SceneMode::WorldMap
            )
        {
            self.rerun_scene_entry_script("post-battle");
            // The same init walks the scene's entries again and uploads every
            // TIM back to the disc's texels (`World::reload_field_tims`).
            // REF: FUN_801D6704 (`0x801D6B0C`)
            self.world.ambient.tim_reload_due = true;
            // ... and allocates the fog pool afresh (`0x801D7364`).
            self.world.reset_fog_for_battle_return();
        }
        // The minigame door-warp's return is the same re-entry: the return
        // warp `FUN_80026018` latches mode 2 (MAIN INIT) with the field-entry
        // word at 2, the warp arm a battle's return takes. `koin3`'s entry
        // tests the dance markers `0x59B` / `0x59C` / `0x59D` the lesson and
        // the contest raise before their warps and spawns the Disco King's
        // verdict (`P2[8]`) and the judging (`P2[9]`); without the re-run the
        // field came back with the marker up and no verdict.
        // The fishing doors leave from the overworlds, and come back to one
        // through the same init.
        // REF: FUN_80026018, FUN_8003ab2c
        if std::mem::take(&mut self.world.minigames.entry_rerun_pending) {
            if matches!(
                self.world.mode,
                legaia_engine_mode::mode::SceneMode::Field
                    | legaia_engine_mode::mode::SceneMode::WorldMap
            ) {
                self.rerun_scene_entry_script("minigame");
                // MAIN INIT's texture walk and fog pool, as on a battle's
                // return: neither asks which mode it came back from.
                self.world.ambient.tim_reload_due = true;
                self.world.reset_fog_for_battle_return();
            }
            self.open_minigame_return_field_init();
        }
        if was_battle
            && matches!(
                self.world.mode,
                legaia_engine_mode::mode::SceneMode::Field
                    | legaia_engine_mode::mode::SceneMode::WorldMap
            )
        {
            self.arm_battle_return_field_init_hold();
        }
        // An instant load runs the slice on the field's first tick.
        if !was_battle && self.world.field_init_hold == 0 {
            self.settle_kept_source_starts();
        }
        self.world
            .materialize_actor_spawns(legaia_engine_core::world::FIELD_SPAWN_START_SLOT);
        self.install_pending_record_spawns(true);
        // Walk-on tile trigger: the per-frame tile compare that spawns a
        // gate-1 trigger's partition-2 record when the player crosses onto
        // its tile - town exits + walk-on story beats. Runs after the world
        // stepped (player position is current) and before the transition
        // drains (a record installed this frame steps from the next tick).
        // The scene-change packet does not load anything: it spawns the
        // streaming actor `FUN_80021934` and returns, and the departing scene
        // keeps running under the actor's `0x46`-frame countdown. Park every
        // transition behind that hold and commit it on the hand-off tick.
        // A pack map's exits: a retail exit raises the named scene change
        // the hold below parks, a map-to-map exit enters at once.
        if let Some(event) = self.step_expansion_map()? {
            return Ok(event);
        }
        // A retail scene's entrances into the pack's maps, and the pause
        // menu's Travel page.
        if let Some(event) = self.step_expansion_entrances() {
            return Ok(event);
        }
        // A golf round or race played on a pack map: enter its map under
        // the running mode seat.
        if let Some(event) = self.sync_pack_mode_map() {
            return Ok(event);
        }
        if self.advance_scene_transition_hold(false) {
            return Ok(SceneTickEvent::Stepped);
        }
        // A request still pending here is the one the hold just released.
        let released = self.world.pending_named_scene_transition.is_some();
        self.dispatch_walk_on_trigger();
        // The streams the world held for this dispatch
        // (`World::walk_on_spawn_due`) run behind the record's first slice.
        self.world.run_owed_field_npc_ambient();
        // The walk-on record takes its first slice inside the dispatch, so
        // an exit record that opens on its `0x3F` (`dolk` `P2[0]`, Drake
        // Castle's gate to `map01`) posts the scene change after the hold
        // above ran. Retail's packet spawns the streaming actor all the same
        // and the castle keeps running under its countdown: park it now
        // rather than letting the drain below enter the world map on the
        // crossing frame.
        // REF: FUN_8001FD44, FUN_80021934
        if !released
            && self.world.pending_named_scene_transition.is_some()
            && self.advance_scene_transition_hold(true)
        {
            return Ok(SceneTickEvent::Stepped);
        }
        // Named scene-change (field-VM op 0x3F) takes precedence over the
        // map-id door-warp: its destination name is carried inline by the op,
        // so it loads directly without the map-id resolver. This is the live
        // consumer of the disc-sourced scene-destination data - the same names
        // [`legaia_engine_field::man_field_scripts::scene_destinations`] catalogs.
        if let Some((name, entry_x, entry_z, dir)) =
            self.world.pending_named_scene_transition.take()
        {
            // Drop a stale map-id request from the same frame; the named target
            // is unambiguous.
            self.world.pending_scene_transition = None;
            // The op's entry tile IS retail's destination-entry operand, so it
            // is armed *before* the initialiser rather than applied after it:
            // the seat then reaches every scene-entry consumer (camera window,
            // region refresh, arrival trigger) instead of arriving one step
            // late, and the picker's cold-spawn relocation stands down for a
            // scene somebody actually walked into.
            self.world.arm_arrival_facing(dir);
            self.set_entry_seat_tile(entry_x, entry_z);
            let departure = self.door_departure();
            if is_world_map_scene(&name) {
                self.enter_world_map_scene(&name)?;
            } else {
                self.enter_field_scene(&name, 0)?;
            }
            // Re-seat through the wall-aware tile helper: the operand above put
            // the player there already, and this adds the floor-height snap and
            // the bounded rescue a door tile that reads as wall needs.
            self.world.seat_player_on_arrival_tile(entry_x, entry_z);
            // ...facing the op's trailing `dir` compass sector (retail
            // resolves it through the SCUS 0x80073F04 table into the
            // arrival-facing global; the engine sets the heading directly).
            self.world.face_player_sector(dir);
            // Walk-on tile trigger at the arrival tile: retail's per-frame
            // tile compare fires immediately on the first post-arrival frame
            // (the last-tile globals are stale from the previous scene), so
            // an arrival onto a gate-1 kind-1 trigger spawns its partition-2
            // record - this is how the opening chain's `map01` fly-in and the
            // natural `town01` opening launch.
            self.spawn_arrival_trigger_record(entry_x, entry_z);
            self.arm_door_field_init_hold(departure);
            return Ok(SceneTickEvent::SceneEntered { name });
        }
        // GAP-1: overworld-portal scene transition. The world-map entity SM
        // emits [`legaia_engine_field::field_events::FieldEvent::WorldMapTransition`] when the
        // player walks onto a portal tile
        // ([`legaia_engine_core::world::World::auto_engage_world_map_portals`] ->
        // `on_scene_transition`); without a consumer it was dropped to the
        // BGM-router `leftover`. Drain it here (the overworld->dungeon hop) and
        // load the destination.
        //
        // The `slot` points back at the engaged entity's config, and only an
        // [`legaia_engine_field::world_map_entity_config::WorldMapEntityConfig::OverworldPortal`] raises the
        // event: it carries the exact CDNAME destination + arrival tile (the
        // `map01` `0x3F` bridge), so it loads that scene and seats the player
        // at the entry tile - the same arrival semantics as the named `0x3F`
        // warp above. `dest_index` is that entrance's `0x3F` index and is
        // **not** resolved as a map id; the door-warp id space belongs to
        // [`legaia_engine_field::world_map_entity_config::WorldMapEntityConfig::MinigameDoor`], which arms the
        // minigame warp drained below instead of raising this event.
        if let Some((dest_index, slot)) = self.world.take_world_map_transition() {
            self.world.pending_scene_transition = None;
            if let Some(
                legaia_engine_field::world_map_entity_config::WorldMapEntityConfig::OverworldPortal {
                    scene_name,
                    entry_x,
                    entry_z,
                    dir,
                    record,
                    object,
                    ..
                },
            ) = self.world.world_map.entity_configs.get(slot as usize)
            {
                let name = scene_name.clone();
                let (entry_x, entry_z, dir, record, object) =
                    (*entry_x, *entry_z, *dir, *record, *object);
                // Retail runs the entrance's partition-2 record on the
                // crossing; the entity SM here keeps only its `0x3F`
                // destination. The flag operations that open the record run
                // before anything else in it, so replaying them leaves the
                // bank as the field VM would - and one of them is system
                // flag 2, which the destination's MAN loader turns into the
                // place-name banner.
                if let Some(man) = self.field_man_cache.clone()
                    && let Ok(mf) = legaia_scene_formats::man_section::parse(&man)
                {
                    let writes = if object {
                        legaia_engine_field::man_field_scripts::flat_record_path_walk(
                            &mf,
                            &man,
                            usize::from(record),
                            &|idx| self.world.system_flag_test(idx),
                        )
                        .map(|(_, w)| w)
                        .unwrap_or_default()
                    } else {
                        crate::place_name_banner::record_leading_flag_writes(
                            &mf,
                            &man,
                            usize::from(record),
                            |idx| self.world.system_flag_test(idx),
                        )
                    };
                    // The record's path to its `0x3F` also carries the
                    // door's sound-flag word: an entrance that raises sub-op
                    // 6 there (`map03` P2[13] into `son`) has the
                    // destination's field init keep the overworld's track,
                    // as `son_field_door_hop` holds `2000` under the park
                    // word.
                    // REF: FUN_801DE840 (op 0x35 sub-op 6 arm 0x801E01D8)
                    let trace = if object {
                        legaia_engine_field::man_field_scripts::flat_record_path_trace(
                            &mf,
                            &man,
                            usize::from(record),
                            &|idx| self.world.system_flag_test(idx),
                        )
                    } else {
                        legaia_engine_field::man_field_scripts::partition2_record_path_trace(
                            &mf,
                            &man,
                            usize::from(record),
                            &|idx| self.world.system_flag_test(idx),
                        )
                    };
                    let keeps_music = trace.as_ref().is_some_and(|t| {
                        matches!(
                            t.end,
                            legaia_engine_field::man_field_scripts::RecordPathEnd::SceneChange(_)
                        ) && t.keeps_music()
                    });
                    for (set, idx) in writes {
                        if set {
                            self.world.system_flag_set(idx);
                        } else {
                            self.world.system_flag_clear(idx);
                        }
                    }
                    if keeps_music {
                        self.world.raise_keep_audio_across_field_init();
                    }
                }
                self.world.arm_arrival_facing(dir);
                self.set_entry_seat_tile(entry_x, entry_z);
                let departure = self.door_departure();
                if is_world_map_scene(&name) {
                    self.enter_world_map_scene(&name)?;
                } else {
                    self.enter_field_scene(&name, 0)?;
                }
                self.world.seat_player_on_arrival_tile(entry_x, entry_z);
                self.world.face_player_sector(dir);
                self.spawn_arrival_trigger_record(entry_x, entry_z);
                self.arm_door_field_init_hold(departure);
                return Ok(SceneTickEvent::SceneEntered { name });
            }
            // The config row is gone (a host installed the event by hand, or
            // the entity set was replaced mid-tick). There is no id space left
            // to resolve `dest_index` against, so drop it rather than route it
            // through a resolver it does not belong to.
            let _ = dest_index;
        }
        // The mode-24 minigame door-warp drains ahead of the map-id
        // transition: it is the op-`0x3E` `op0 >= 100` arm, and its id is a
        // minigame sub-id, not a map id (see `legaia_engine_mode::minigame_entry`).
        if let Some(outcome) = self.drain_minigame_warp() {
            self.last_minigame_warp = Some(outcome);
            return Ok(SceneTickEvent::Stepped);
        }
        if let Some(map_id) = self.world.pending_scene_transition.take() {
            match self.map_resolver.resolve(map_id) {
                Some(name) => {
                    if is_world_map_scene(&name) {
                        self.enter_world_map_scene(&name)?;
                    } else {
                        self.enter_field_scene(&name, 0)?;
                    }
                    return Ok(SceneTickEvent::SceneEntered { name });
                }
                None => {
                    return Ok(SceneTickEvent::UnknownMapId { map_id });
                }
            }
        }
        Ok(SceneTickEvent::Stepped)
    }

    /// The world-side frame tail a headless driver owes after each
    /// [`Self::tick`]: seat a requested summon creature unrendered, run
    /// [`legaia_engine_core::world::World::step_world_frame_tail`] with the clip banks the
    /// scene's actors were bound from ([`Self::headless_clip_banks`], none when
    /// nothing bound them), and
    /// step [`legaia_engine_core::world::World::step_field_vram_effects`] over the scene's
    /// own VRAM image. `engine-session`'s `BootSession` runs exactly this on
    /// every tick it does not hand to a play host. It runs no follow camera,
    /// so no cull view is published and the field frame cost prices nothing:
    /// a headless driver stays on the installed step where the session's
    /// priced frames move (a voice line's stop watch takes them to `4`).
    ///
    /// The tail is not presentation-only. The VRAM step is where the ambient
    /// move-VM parts tick (`World::step_ambient_fx`), and a part staged by
    /// op `0x34` sub-3 is what flips the system flag a `4C C5` / `4C C6` wait
    /// holds on (`2F 1C` / `2F 1D`): `garmel` P2[12] stages record 2 with
    /// `B4 1D 30 01` and parks on `4C C6 0A 00` until that part clears
    /// `0x0A`, and `rugi` P2[72] parks on the same wait ahead of its player
    /// tilt (`engine-session`'s `player_tilt_live_disc`). A driver that ticks
    /// the scene without this tail parks there for good. What the tail hands back for drawing is returned; a headless
    /// caller drops it.
    pub fn step_headless_frame_tail(&mut self) -> legaia_engine_core::world::WorldFrameTail {
        self.world.seat_summon_creature_unrendered();
        let banks = self
            .headless_clip_banks
            .as_ref()
            .filter(|b| b.scene == self.world.active_scene_label);
        let tail = self.world.step_world_frame_tail(
            banks.and_then(|b| b.scene_anm.as_ref()),
            banks.and_then(|b| b.locomotion_anm.as_ref()),
            |slot| banks.and_then(|b| b.targets.get(&slot).copied()),
        );
        if let Some(res) = self.resources.as_mut() {
            let _ = self.world.step_field_vram_effects(&mut res.vram, false);
        }
        tail
    }

    /// Measure the field scene's luminance for the volumetric ground fog
    /// (`legaia_render_kernels::fog_volume::scene_luminance` over every textured mesh the
    /// scene's resources carry), once per scene label and only while the
    /// enhancement is on. Both play hosts tick through here, so both draw
    /// the bank at the same brightness.
    fn measure_fog_volume_light(&mut self) {
        if !self.world.toggles.volumetric_fog
            || self.world.mode != legaia_engine_mode::mode::SceneMode::Field
            || self
                .world
                .fog_volume
                .field_luma
                .as_ref()
                .is_some_and(|(l, _)| *l == self.world.active_scene_label)
        {
            return;
        }
        let Some(res) = self.resources.as_ref() else {
            return;
        };
        let meshes: Vec<legaia_tmd::mesh::VramMesh> = res
            .tmds
            .iter()
            .map(|t| legaia_tmd::mesh::tmd_to_vram_mesh(&t.tmd, &t.raw))
            .collect();
        if let Some(l) =
            legaia_render_kernels::fog_volume::scene_luminance(&res.vram, meshes.iter())
        {
            self.world.fog_volume.field_luma = Some((self.world.active_scene_label.clone(), l));
        }
    }
}

/// A held door's poll loop on a drive that takes time to seek
/// ([`SceneHost::step_door_seek_poll`]).
#[derive(Debug, Clone)]
pub(crate) struct DoorSeekPoll {
    /// Vsyncs of the hold left when the loop opens.
    pub(crate) left: u16,
    /// The door keeps the music, so the loop reads no track.
    pub(crate) keeps_music: bool,
    /// The init's last read ahead of the loop is a field-menu overlay's.
    pub(crate) overlay_swap: bool,
    /// The entry slice's music words, held until the track's read ends;
    /// `None` until the loop opens.
    pub(crate) bgm: Option<Vec<legaia_engine_field::field_events::FieldEvent>>,
}

/// A held door's close of the field-BGM source, on the init's clock.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DoorBgmClose {
    /// Vsyncs of the hold left when the decrescendo starts.
    pub(crate) ramp_left: u16,
    /// Vsyncs of the hold left when the source closes: the poll's reads.
    pub(crate) close_left: u16,
    pub(crate) step: DoorBgmCloseStep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DoorBgmCloseStep {
    /// The entry's close command has not been routed.
    Waiting,
    /// Routed, the decrescendo still ahead.
    Routed,
    /// The decrescendo runs, the close ahead.
    Ramping,
}

/// Drop every track start of an install slice but its last, and return that
/// one's id. The init's poller runs behind the slice and reads the last word
/// alone, so the starts ahead of it are never loaded and end nothing. Where
/// the last is the park word, nothing is loaded at all
/// (`0x8002454C..0x80024560`): `korb3`'s entry starts `2062` and parks, and
/// Gaza's theme plays on to the field's first frame.
// REF: FUN_800243F0, FUN_801D6704 (0x801D72D4..0x801D7320)
fn keep_last_start(events: &mut Vec<legaia_engine_field::field_events::FieldEvent>) -> Option<u16> {
    use legaia_engine_field::field_events::FieldEvent;
    let start = |e: &FieldEvent| match e {
        FieldEvent::Bgm {
            text_id,
            sub_op: 1 | 9,
        } => Some(*text_id),
        _ => None,
    };
    let last = events.iter().rposition(|e| start(e).is_some())?;
    let id = start(&events[last]);
    let mut at = 0;
    events.retain(|e| {
        at += 1;
        at > last || start(e).is_none()
    });
    id
}

/// A held battle return's score commands, waiting for the init's clock
/// (`SceneHost::step_battle_return_bgm`).
#[derive(Debug)]
pub(crate) struct BattleReturnBgm {
    /// Vsyncs of the hold left when the battle score's decrescendo starts;
    /// `None` once it has.
    ramp_left: Option<u16>,
    /// The battle source's close and the field track's start, in order.
    events: Vec<legaia_engine_field::field_events::FieldEvent>,
}

/// The outgoing scene's state a door's field init is timed from
/// ([`legaia_engine_system::mode_entry_init::DoorFieldInit`]).
#[derive(Debug, Clone, Copy)]
pub(super) struct DoorDeparture {
    keeps_music: bool,
    source_open: bool,
    step: u8,
    /// The outgoing scene's world-map byte (`_DAT_8007B6A8`, the save
    /// permission bit): which field-menu overlay loader B holds.
    world_map: bool,
    /// The scene change comes out of a movie.
    pub(super) movie: bool,
}

#[cfg(test)]
mod last_start_tests {
    use super::keep_last_start;
    use legaia_engine_core::world::BGM_PARK_SENTINEL;
    use legaia_engine_field::field_events::FieldEvent;

    fn bgm(text_id: u16, sub_op: u8) -> FieldEvent {
        FieldEvent::Bgm { text_id, sub_op }
    }

    #[test]
    fn the_poller_reads_the_slices_last_word_alone() {
        let mut slice = vec![
            bgm(0x807F, 8),
            bgm(2062, 1),
            bgm(BGM_PARK_SENTINEL, 1),
            bgm(0, 2),
        ];
        assert_eq!(keep_last_start(&mut slice), Some(BGM_PARK_SENTINEL));
        assert_eq!(slice.len(), 3, "the start ahead of the park is gone");
        let mut none = vec![bgm(0, 2)];
        assert_eq!(keep_last_start(&mut none), None);
        assert_eq!(none.len(), 1);
    }
}

//! The world's side of the slot-2 / slot-6 SFX bank residency: the per-tick
//! sync hosts call, and field-VM op `0x36` sub `3`'s audio release. The
//! residency kernel itself is [`legaia_engine_mode::sfx_residency`].

use legaia_engine_mode::sfx_residency::SharedRegionBank;

use super::*;

impl World {
    /// Advance the slot-2 / slot-6 residency to the world's current mode and
    /// scene ([`legaia_engine_mode::sfx_residency::SfxBankResidency::sync`]), and return the bank the shared
    /// region should hold. Hosts call it once per tick and restage the region
    /// when the answer changes.
    pub fn sync_sfx_residency(&mut self) -> Option<SharedRegionBank> {
        let side_band = self
            .side_band_bank()
            .filter(|b| b.slot == 6)
            .map(|b| (b.request, b.prot_entry));
        let mode = self.mode;
        // `FUN_800520F0` picks the bank off `DAT_8007BD11`, party seat 1's
        // roster id (`0x80052378..0x80052398`).
        let seat1 = if self.party.party_count > 1 {
            self.battle_party_char_id(1)
        } else {
            0
        };
        let class2 = SharedRegionBank::class2_for_seat1(seat1);
        self.audio
            .residency
            .sync(mode, &self.active_scene_label, side_band, class2)
    }

    /// The bank the shared slot-2 / slot-6 region holds, as of the last
    /// [`Self::sync_sfx_residency`].
    pub fn shared_sfx_bank(&self) -> Option<SharedRegionBank> {
        self.audio.residency.shared
    }

    /// Run field-VM op `0x36` sub `3` - `FUN_801D8450` - against the engine:
    /// replay [`legaia_engine_field::field_audio_release::field_audio_release_steps`] in
    /// retail's order. The two voice stops cross to the host
    /// ([`Self::take_sfx_voice_stops`]); the slot-6 close and the latch clear
    /// land on [`legaia_engine_mode::sfx_residency::SfxBankResidency::side_band_teardown`]; the
    /// forced-channel latch `_DAT_8007BA88` is [`crate::world::AudioState`]'s
    /// `sfx_forced_bank`.
    pub fn release_field_audio(&mut self) {
        use legaia_engine_field::field_audio_release::{FIELD_CUE_GLOBAL_B, ReleaseStep};
        for step in legaia_engine_field::field_audio_release::field_audio_release_steps() {
            match step {
                ReleaseStep::StopVoice(v) => self.audio.sfx_voice_stops.push(v as u8),
                ReleaseStep::ReleaseVabSlot(_) => self.audio.residency.side_band_teardown(),
                ReleaseStep::ClearGlobal(FIELD_CUE_GLOBAL_B) => {
                    self.audio.residency.field_bank_latch = false;
                }
                ReleaseStep::ClearGlobal(_) => self.audio.sfx_forced_bank = None,
            }
        }
    }

    /// The field init's voice teardown: `FUN_801D6704` keys off voices
    /// `0x10..0x17` with their volume zeroed (`0x801D6BB0..0x801D6BDC`,
    /// `FUN_800657D0` then `FUN_800653C8` per voice) unless sound-flag bit 2
    /// (op-`0x35` sub-op `6`) or the warp-entry word `_DAT_8007B8B8` is up
    /// (`0x801D6B84..0x801D6BA8`), and clears bit 2 later in the same init
    /// (`0x801D7348`). That is the span the SFX ring's one-shots descend from
    /// and the positional emitters key on, so a looping emitter does not
    /// outlive the door its scene was left by. The engine's field entry is
    /// always a cold one (a battle return keeps the scene resident), so the
    /// warp-entry gate is never up here.
    ///
    /// The same bit decides the field BGM. With it clear the init ramps the
    /// field-BGM source down (`FUN_80062004(.., 0x78)`, `0x801D6AC0`) and,
    /// once the map is read, detaches and closes it (`FUN_800266E0` +
    /// `FUN_80026520` on `0x8007052C`, `0x801D7154..0x801D7170`), then forces
    /// the loaded-index barrier to `-100` so the poller loads the scene's
    /// track afresh - the same id included. The ramp is a decrescendo of the
    /// whole sequence level over `0x78` ticks (`FUN_80062004` ->
    /// `FUN_80061EDC`, the amount clamped to the current level, flag `0x20`),
    /// so by the close the score is silent and its killed notes release
    /// unheard. The engine's load is instant: the host's close
    /// ([`crate::world::BGM_SUB_OP_ENGINE_FIELD_CLOSE`],
    /// `BgmDirector::close_field_source`) runs the ramp as a short fade to
    /// silence before the next scene's bank is uploaded. With it set, the source is
    /// left sounding and the entry script's head start is latched, not
    /// loaded ([`crate::world::AudioState::bgm_entry_latch`]).
    ///
    /// PORT: FUN_801D6704 (0x801D6B84..0x801D6BDC, 0x801D7154..0x801D7170, 0x801D7348)
    // REF: FUN_80062004, FUN_80061EDC, FUN_800657D0, FUN_800653C8, FUN_800266E0, FUN_80026520
    pub fn release_field_init_voices(&mut self) {
        let keep = std::mem::take(&mut self.audio.keep_audio_across_field_init);
        self.audio.bgm_entry_latch = keep;
        // The init drives the swap poller to completion in a loop with no
        // vsync wait (`0x801D72D4..0x801D7320`): a walk in flight ends with
        // the load, and the install slice's own start loads the same way.
        self.audio.bgm_swap.cancel();
        self.audio.poller_read = None;
        self.audio.bgm_field_init_open = true;
        self.audio.field_init_side_band_park = false;
        // The same loop runs until the side-band pair is level too
        // (`bne a0,v0,0x801D72D4` at `0x801D7300`).
        if !self.audio.sound_stream.is_settled() {
            self.land_side_band();
        }
        if !keep {
            // The close's `FUN_800266E0` (`0x801D7154`) disarms a timed
            // release; behind sub-op 6 a release armed before the door
            // counts on in the next scene.
            self.disarm_sound_release();
            self.audio.bgm_parked_over_track = false;
            self.audio.bgm_muted_attach = None;
            self.audio.bgm_slot_closes = self.audio.bgm_slot_closes.wrapping_add(1);
            self.audio.bgm_init_load_owed = true;
            self.audio.bgm_word_latched = false;
            self.audio.sfx_voice_mutes.extend(0x10..=0x17);
            self.pending_field_events.push(FieldEvent::Bgm {
                text_id: 0,
                sub_op: crate::world::BGM_SUB_OP_ENGINE_FIELD_CLOSE,
            });
        }
    }

    /// Open the field init's BGM window for the scene-entry script a battle
    /// return re-runs.
    ///
    /// Retail leaves a fight through MAIN INIT: the MAN installer
    /// `FUN_8003AEB0` runs the entry script's first slice (`FUN_8003AB2C` at
    /// `0x8003BAD8`) and the field init then drives the swap poller to
    /// completion with no vsync wait (`0x801D72D4..0x801D7320`), after forcing
    /// the loaded index to `-100` (`0x801D70D4`). A start the re-run issues
    /// therefore loads with the field, its track at its head before the first
    /// field frame, and not a settle and a read later. Without the window the
    /// re-run's starts took the mid-scene walk: the field played silent for
    /// sixty-odd frames after every fight.
    ///
    /// PORT: FUN_801D6704 (0x801D70D4, 0x801D72D4..0x801D7320)
    // REF: FUN_8003AEB0, FUN_8003AB2C, FUN_800243F0
    pub fn open_battle_return_field_init(&mut self) {
        self.audio.bgm_swap.cancel();
        self.audio.poller_read = None;
        self.audio.bgm_field_init_open = true;
        self.audio.bgm_muted_attach = None;
        self.audio.field_init_side_band_park = false;
        if !self.audio.sound_stream.is_settled() {
            self.land_side_band();
        }
    }

    /// Raise sound-flag bit 2 as op-`0x35` sub-op 6 does (`0x801E01D8`), for
    /// a door record the field VM does not run: the overworld entity SM keeps
    /// only an entrance's `0x3F`, and the host replays the rest of the
    /// record's path ([`Self::release_field_init_voices`] consumes the bit).
    pub fn raise_keep_audio_across_field_init(&mut self) {
        self.audio.keep_audio_across_field_init = true;
    }

    /// Whether sound-flag bit 2 (op-`0x35` sub-op `6`) is up for the next
    /// field init: the init keeps the field-BGM source sounding and loads no
    /// track ([`Self::release_field_init_voices`]), which is what decides how
    /// long its load holds
    /// ([`legaia_engine_system::mode_entry_init::door_field_init_hold_vsyncs`]).
    pub fn keeps_audio_across_field_init(&self) -> bool {
        self.audio.keep_audio_across_field_init
    }

    /// Whether the field-BGM source `0x8007052C` holds a track a door's
    /// field init would close (`_DAT_80070534`, tested at `0x801D6A9C`): the
    /// track word names one, or is a park over a track nothing has closed
    /// ([`crate::world::AudioState::bgm_parked_over_track`]). The close costs the init two vsyncs
    /// ([`legaia_engine_system::mode_entry_init::DOOR_FIELD_INIT_SOURCE_CLOSE_VSYNCS`]).
    pub fn field_bgm_source_open(&self) -> bool {
        self.audio.current_bgm.is_some_and(|id| {
            id != crate::world::BGM_PARK_SENTINEL || self.audio.bgm_parked_over_track
        })
    }

    /// Drain the SPU voices field-VM ops asked the host to stop this tick.
    pub fn take_sfx_voice_stops(&mut self) -> Vec<u8> {
        let stops = std::mem::take(&mut self.audio.sfx_voice_stops);
        if let Some(tap) = self.audio.sfx_voice_tap.as_mut() {
            tap.extend(stops.iter().map(|&v| Err(v)));
        }
        stops
    }

    /// Drain the SPU voices the field init silences this tick: each takes
    /// volume `0` and then a key-off, retail's `FUN_800657D0(v, 0, 0)` +
    /// `FUN_800653C8(v)` pair ([`Self::release_field_init_voices`]).
    pub fn take_sfx_voice_mutes(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.audio.sfx_voice_mutes)
    }

    /// Drain the voices a minigame keyed directly this tick
    /// ([`crate::world::AudioState::sfx_voice_keys`]). Each host keys them
    /// through its explicit voice-attr door (`key_on_voice_attr`).
    pub fn take_sfx_voice_keys(
        &mut self,
    ) -> Vec<legaia_engine_minigames::other_game_overlay::VoiceAttrCue> {
        let keys = std::mem::take(&mut self.audio.sfx_voice_keys);
        if let Some(tap) = self.audio.sfx_voice_tap.as_mut() {
            tap.extend(keys.iter().copied().map(Ok));
        }
        keys
    }

    /// Drain the positional emitters' key / volume / release calls this tick
    /// ([`crate::world::AudioState::sfx_emitter_ops`]). The audio director
    /// resolves each cue's descriptor and bank and drives the voices.
    pub fn take_sfx_emitter_ops(&mut self) -> Vec<legaia_engine_vm::sfx_emitter::EmitterOp> {
        std::mem::take(&mut self.audio.sfx_emitter_ops)
    }

    /// Drain only the emitters' releases, leaving their keys and volume
    /// calls queued: a release is the departing scene's free of a voice its
    /// own emitter keyed (`FUN_800250D4` from the actor-list walk's
    /// teardown), which keys the voice off at once whatever the audio is
    /// doing, where a key waits for the next scene's banks.
    pub fn take_sfx_emitter_releases(&mut self) -> Vec<legaia_engine_vm::sfx_emitter::EmitterOp> {
        let (releases, rest) = std::mem::take(&mut self.audio.sfx_emitter_ops)
            .into_iter()
            .partition(|op| matches!(op, legaia_engine_vm::sfx_emitter::EmitterOp::Release { .. }));
        self.audio.sfx_emitter_ops = rest;
        releases
    }

    /// The last pass of a scene that a door leaves: every positional emitter
    /// keys its voices off and halts. The transition actor raises
    /// `_DAT_8007B9EC` on the tick it stores mode `2` (`0x80021AE0`), and the
    /// emitter arm reads it behind its box test. Nothing there asks for
    /// sub-op `6`'s bit, so a door that keeps the music, which skips the field
    /// init's own mutes, still ends the old scene's loops. Called while the
    /// parts are live, ahead of the entry that drops them.
    ///
    /// PORT: FUN_80021DF4 (0x80022530..0x80022564, the arm under `_DAT_8007B9EC`)
    pub fn release_scene_emitters(&mut self) {
        use legaia_engine_vm::sfx_emitter::{EmitterListener, EmitterOp};
        let listener = EmitterListener {
            release_all: true,
            ..self.sfx_emitter_listener()
        };
        let mut released = Vec::new();
        for part in self.ambient.fx.iter_mut().filter(|p| !p.finished) {
            let op = legaia_engine_vm::sfx_emitter::emitter_tick(&mut part.state, &listener);
            if let Some(EmitterOp::Release { cue, voice }) = op {
                released.push((cue, voice));
            }
        }
        for (cue, voice) in released {
            // A runtime cue's voice count is a row of this scene's bank, and
            // the host drains the calls with the next scene's bank in place:
            // its voices are named here.
            let row = i16::try_from(cue)
                .ok()
                .and_then(|id| self.runtime_sfx_descriptor(id));
            match row {
                Some(row) => self.audio.sfx_voice_stops.extend(
                    legaia_engine_vm::sfx_emitter::emitter_voices(voice, row[3])
                        .filter_map(|v| u8::try_from(v).ok()),
                ),
                None => self
                    .audio
                    .sfx_emitter_ops
                    .push(EmitterOp::Release { cue, voice }),
            }
        }
    }

    /// Drop every positional emitter's key-on latch, so the next field tick
    /// keys its voices again ([`legaia_engine_vm::sfx_emitter::EMITTER_STOP_FLAG`]).
    ///
    /// For a way back into the field that leaves the voices off or in other
    /// hands. Retail's field init rebuilds the actor lists and the entry
    /// script spawns the emitters afresh, latch clear; the engine keeps the
    /// parts resident across a fight or a minigame.
    pub(crate) fn rekey_sound_emitters(&mut self) {
        use legaia_engine_vm::sfx_emitter::{EMITTER_RENDER_MODE, EMITTER_STOP_FLAG};
        for part in &mut self.ambient.fx {
            if part.state.move_submode == EMITTER_RENDER_MODE {
                part.state.flags |= EMITTER_STOP_FLAG;
            }
        }
    }

    /// Install the camera focus as retail stores it (`_DAT_80089118` /
    /// `_DAT_80089120`, negated) - what the sound emitters listen from and
    /// move-VM ext `0x24` seats a part on. The session writes the frame's
    /// camera here before the world tick
    /// ([`legaia_engine_field::camera_rig::CameraRig::focus_stored`]).
    pub fn set_camera_focus_stored(&mut self, focus_stored_x: i32, focus_stored_z: i32) {
        self.camera.focus_stored = [focus_stored_x, focus_stored_z];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_mode::mode::SceneMode;
    use legaia_engine_mode::sfx_residency::minigame_slot2_bank;

    fn world_in(mode: SceneMode, scene: &str) -> World {
        let mut w = World::new();
        w.mode = mode;
        w.active_scene_label = scene.into();
        w
    }

    /// The field-BGM source a door's init closes is open on a named track and
    /// on a park over one, not on a park behind the close or with no track
    /// started.
    #[test]
    fn the_field_bgm_source_is_open_on_a_named_track() {
        let mut w = world_in(SceneMode::Field, "juui1");
        assert!(!w.field_bgm_source_open());
        w.audio.current_bgm = Some(crate::world::BGM_PARK_SENTINEL);
        assert!(!w.field_bgm_source_open());
        w.audio.current_bgm = Some(2011);
        assert!(w.field_bgm_source_open());
        w.audio.current_bgm = Some(crate::world::BGM_PARK_SENTINEL);
        w.audio.bgm_parked_over_track = true;
        assert!(w.field_bgm_source_open());
        w.release_field_init_voices();
        assert!(!w.field_bgm_source_open());
    }

    /// The tick after a door's field init opens a game frame at once.
    #[test]
    fn the_first_tick_after_a_field_init_opens_a_game_frame() {
        let mut w = world_in(SceneMode::Field, "rugi");
        w.clock.frame_step = 3;
        w.clock.actor_vsync_accum = 0;
        w.open_game_frame_after_field_init();
        assert_eq!(w.clock.actor_vsync_accum, 2);
        assert_eq!(w.ambient.clut_vsync_accum, 2);
    }

    #[test]
    fn field_entry_loads_the_field_bank_once() {
        let mut w = world_in(SceneMode::Field, "town01");
        assert_eq!(w.sync_sfx_residency(), Some(SharedRegionBank::FIELD));
        assert!(w.audio.residency.field_bank_latch);
        w.active_scene_label = "town02".into();
        assert_eq!(w.sync_sfx_residency(), Some(SharedRegionBank::FIELD));
    }

    #[test]
    fn battle_swaps_the_region_and_the_field_reloads_on_return() {
        let mut w = world_in(SceneMode::Field, "town01");
        w.sync_sfx_residency();
        w.mode = SceneMode::Battle;
        assert_eq!(w.sync_sfx_residency(), Some(SharedRegionBank::CLASS2));
        assert!(!w.audio.residency.field_bank_latch);
        w.mode = SceneMode::Field;
        assert_eq!(w.sync_sfx_residency(), Some(SharedRegionBank::FIELD));
    }

    #[test]
    fn terra_on_seat_one_takes_the_alternate_class_two_bank() {
        let mut w = world_in(SceneMode::Field, "town01");
        w.sync_sfx_residency();
        w.party.party_count = 2;
        w.party.active_party = vec![0, 3];
        w.mode = SceneMode::Battle;
        assert_eq!(w.sync_sfx_residency(), Some(SharedRegionBank::CLASS2_ALT));
        w.mode = SceneMode::Field;
        w.sync_sfx_residency();
        w.party.active_party = vec![0, 1];
        w.mode = SceneMode::Battle;
        assert_eq!(w.sync_sfx_residency(), Some(SharedRegionBank::CLASS2));
    }

    #[test]
    fn a_minigame_takes_slot_two_and_clears_the_latch() {
        let mut w = world_in(SceneMode::Field, "town01");
        w.sync_sfx_residency();
        w.mode = SceneMode::Fishing;
        let b = w.sync_sfx_residency().unwrap();
        assert_eq!((b.slot, b.prot_entry), (2, 1197));
        w.mode = SceneMode::Field;
        assert_eq!(w.sync_sfx_residency(), Some(SharedRegionBank::FIELD));
    }

    #[test]
    fn baka_leaves_slot_six_open_over_the_class2_samples() {
        let mut w = world_in(SceneMode::Field, "town01");
        w.sync_sfx_residency();
        assert!(w.audio.residency.slot_open(6));
        w.mode = SceneMode::BakaFighter;
        assert_eq!(w.sync_sfx_residency(), Some(SharedRegionBank::CLASS2));
        let r = &w.audio.residency;
        assert!(r.slot_open(2) && r.slot_open(6), "both enables up");
        assert_eq!(r.stale_open_slot(), Some(6));
        assert!(!r.field_bank_latch);
        // The field init closes 2 and reloads 0876 into 6.
        w.mode = SceneMode::Field;
        assert_eq!(w.sync_sfx_residency(), Some(SharedRegionBank::FIELD));
        let r = &w.audio.residency;
        assert!(!r.slot_open(2) && r.slot_open(6));
        assert_eq!(r.stale_open_slot(), None);
    }

    #[test]
    fn a_dome_leg_is_a_battle_for_the_region() {
        let mut w = world_in(SceneMode::Field, "town01");
        w.sync_sfx_residency();
        w.mode = SceneMode::MuscleDome;
        assert_eq!(w.sync_sfx_residency(), Some(SharedRegionBank::CLASS2));
        let r = &w.audio.residency;
        assert!(r.slot_open(2) && !r.slot_open(6), "the 0x14 close arm ran");
        assert_eq!(r.stale_open_slot(), None);
        assert_eq!(minigame_slot2_bank(SceneMode::MuscleDome), None);
    }

    #[test]
    fn battle_closes_slot_six() {
        let mut w = world_in(SceneMode::Field, "town01");
        w.sync_sfx_residency();
        w.mode = SceneMode::Battle;
        w.sync_sfx_residency();
        assert!(!w.audio.residency.slot_open(6));
        assert!(w.audio.residency.slot_open(2));
    }

    #[test]
    fn the_pause_menu_leaves_the_region_alone() {
        let mut w = world_in(SceneMode::Field, "town01");
        w.sync_sfx_residency();
        w.mode = SceneMode::Menu;
        assert_eq!(w.sync_sfx_residency(), Some(SharedRegionBank::FIELD));
        w.mode = SceneMode::Field;
        assert_eq!(w.sync_sfx_residency(), Some(SharedRegionBank::FIELD));
        assert!(w.audio.residency.field_bank_latch);
    }

    #[test]
    fn teardown_silences_slot_six_until_the_next_field_init() {
        let mut w = world_in(SceneMode::Field, "town01");
        w.sync_sfx_residency();
        w.audio.residency.side_band_teardown();
        assert_eq!(w.sync_sfx_residency(), None);
        w.active_scene_label = "town02".into();
        assert_eq!(w.sync_sfx_residency(), Some(SharedRegionBank::FIELD));
    }

    #[test]
    fn op_36_sub_3_stops_the_top_voices_and_closes_slot_six() {
        let mut w = world_in(SceneMode::Field, "town01");
        w.sync_sfx_residency();
        w.release_field_audio();
        assert_eq!(w.take_sfx_voice_stops(), vec![0x17, 0x16]);
        assert!(!w.audio.residency.field_bank_latch);
        assert_eq!(w.shared_sfx_bank(), None);
    }

    /// `FUN_801D6704` keys off voices `0x10..0x17` on every field init,
    /// unless op-`0x35` sub-op `6` raised sound-flag bit 2 first; the init
    /// clears the bit, so it covers one entry only.
    #[test]
    fn field_init_keys_off_the_cue_voices_unless_sub_op_6_kept_them() {
        let mut w = world_in(SceneMode::Field, "rayman");
        w.release_field_init_voices();
        assert_eq!(w.take_sfx_voice_mutes(), (0x10..=0x17).collect::<Vec<u8>>());
        assert!(
            w.take_sfx_voice_stops().is_empty(),
            "a mute, not a bare key-off"
        );
        w.audio.keep_audio_across_field_init = true;
        w.release_field_init_voices();
        assert!(w.take_sfx_voice_mutes().is_empty(), "bit 2 keeps them");
        w.release_field_init_voices();
        assert_eq!(w.take_sfx_voice_mutes().len(), 8, "for one init only");
    }

    /// The same bit decides the field BGM: a plain init closes the field-BGM
    /// source (`0x801D7154..0x801D7170`); a kept one leaves it sounding and
    /// opens the install slice's latch instead.
    #[test]
    fn field_init_closes_the_score_unless_sub_op_6_kept_it() {
        let stops = |w: &mut World| {
            w.drain_field_events()
                .iter()
                .filter(|e| {
                    matches!(e, FieldEvent::Bgm { sub_op, .. }
                        if *sub_op == crate::world::BGM_SUB_OP_ENGINE_FIELD_CLOSE)
                })
                .count()
        };
        let mut w = world_in(SceneMode::Field, "rayman");
        w.release_field_init_voices();
        assert_eq!(stops(&mut w), 1);
        assert!(!w.audio.bgm_entry_latch);
        w.audio.keep_audio_across_field_init = true;
        w.release_field_init_voices();
        assert_eq!(stops(&mut w), 0, "bit 2 keeps the score");
        assert!(w.audio.bgm_entry_latch);
    }
}

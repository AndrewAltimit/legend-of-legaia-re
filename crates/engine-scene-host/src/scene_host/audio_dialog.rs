//! `SceneHost` BGM/VAB byte access, dialog panel open/clear, and BGM event routing.

use super::*;

/// The slide length the field init hands its decrescendo of the field score
/// (`li a2,0x78` ahead of `FUN_80062004` at `0x801D6AC0`).
const FIELD_INIT_DECRESCENDO_TICKS: i32 = 0x78;

impl SceneHost {
    /// The SEQ bytes at the scene block's `block_start + 6 + id` for a
    /// scene-local id (`< 2000`) - the index `FUN_800243F0` stores into
    /// `_DAT_8007BAB8` for change detection. It is **not** what retail
    /// loads: the resolver overwrites the load index with the `music_01`
    /// fallback ([`super::SCENE_LOCAL_BGM_FALLBACK_ID`]), and
    /// [`Self::route_bgm_events`] plays that. Kept for the audio-trace
    /// oracle's scene-local sweep. Returns `None` when no scene is loaded or
    /// no SEQ-bearing entry maps to the id.
    ///
    /// REF: FUN_800243F0 (the change-detection index only; the resolver's
    /// port is [`Self::music_bank_entry_bytes`])
    pub fn bgm_seq_bytes(&self, bgm_id: u16) -> Result<Option<Arc<Vec<u8>>>> {
        let Some(assets) = self.assets.as_ref() else {
            return Ok(None);
        };
        let Some(entry_idx) = assets.bgm_seq_entry(bgm_id) else {
            return Ok(None);
        };
        let bytes = self.index.entry_bytes(entry_idx)?;
        let offset = assets.bgm_seq_offset(bgm_id).unwrap_or(0);
        if offset == 0 {
            Ok(Some(bytes))
        } else if offset < bytes.len() {
            // Slice past the chunk-header wrapper so the returned bytes
            // start at the `pQES` magic. Allocates a fresh Arc - the
            // caller usually parses once and caches the resulting Seq.
            Ok(Some(Arc::new(bytes[offset..].to_vec())))
        } else {
            Ok(None)
        }
    }

    /// Hand the world the install price of the start its swap poller began
    /// last tick ([`World::take_bgm_install_price_owed`]), resolved as
    /// [`Self::route_bgm_events`] resolves the stream. A host with no
    /// director routes no start, and its install frame ran at its
    /// neighbours' price: `ropeway` `P2[31]`'s install of `2040` runs `554`
    /// hblanks on PCSX-Redux against `420` around it, and the ring holds step
    /// `3` for sixteen frames after.
    ///
    /// [`World::take_bgm_install_price_owed`]: legaia_engine_core::world::World::take_bgm_install_price_owed
    ///
    /// REF: FUN_8001E54C
    pub(crate) fn price_owed_bgm_install(&mut self) -> Result<()> {
        let Some(text_id) = self.world.take_bgm_install_price_owed() else {
            return Ok(());
        };
        if legaia_engine_expansion::audio::is_pack_track(text_id) {
            return Ok(());
        }
        if let Some(entry) = self.music_bank_entry_bytes(super::bgm_bank_id(text_id))? {
            self.world
                .set_bgm_install_cycles(legaia_engine_system::chunk_install::install_cycles(
                    &entry,
                ));
        }
        Ok(())
    }

    /// Raw `music_01` bank entry bytes for a **global-pool** BGM id
    /// (`>= 2000`): the whole `[VAB][SEQ]` pair the director uploads + plays
    /// itself (via [`BgmDirector::start_owned_vab`]). Global ids are
    /// `2000 + sound-test slot`, resolved to an extraction PROT entry through
    /// the piecewise bank map ([`legaia_engine_system::music_labels::prot_entry_for_bgm_id`] -
    /// the bank is not a single linear run). Returns `None` for scene-local ids, ids past
    /// the bank, or when the entry can't be read. This is the global half of
    /// the retail `FUN_800243F0` resolver that [`Self::bgm_seq_bytes`] left
    /// unmodeled - every real music cue (field, battle, minigame) is a global
    /// track, so this is the path most BGM actually takes.
    ///
    /// The ending theme [`legaia_engine_system::mode_entry_init::FIELD_BGM_TWO_PART_ID`] is
    /// the one id retail does not play from its bank slot: the field
    /// initialiser stages its score and instruments from two other entries on
    /// sound slot 10 ([`legaia_engine_system::mode_entry_init::field_bgm_plan`]). Its bytes
    /// here are that pair composed into one stream
    /// ([`legaia_engine_system::mode_entry_init::two_part_bgm_stream`]), so both play hosts
    /// stage it through the same owned-VAB path as every other track.
    ///
    /// This is the half of `FUN_800243F0` that runs in play: the op-`0x35`
    /// start arm of [`Self::route_bgm_events`] asks it for every track, after
    /// applying the scene-local overwrite
    /// ([`super::SCENE_LOCAL_BGM_FALLBACK_ID`], the `0x800245A4..0x800245BC`
    /// arm), and the hosts' battle / minigame BGM restores ask it directly.
    ///
    /// PORT: FUN_800243F0 (the BGM-id -> PROT-slot resolution; the retail
    /// double-buffered async load poller around it is host-replaced by the
    /// engine-audio Sequencer + this synchronous byte access)
    pub fn music_bank_entry_bytes(&self, bgm_id: u16) -> Result<Option<Arc<Vec<u8>>>> {
        use legaia_engine_system::mode_entry_init::{field_bgm_plan, two_part_bgm_stream};
        // No latch and no playing slot: re-starts are the director's to
        // suppress, as for every other track.
        if let Some([seq_raw, vab_raw]) =
            field_bgm_plan(u32::from(bgm_id), 0, u32::MAX, false).two_part_streams
        {
            let read = |raw: u32| {
                legaia_overlay_images::boot_overlay::raw_to_extraction(raw)
                    .and_then(|e| self.index.entry_bytes(e).ok())
            };
            let (Some(seq), Some(vab)) = (read(seq_raw), read(vab_raw)) else {
                return Ok(None);
            };
            return Ok(two_part_bgm_stream(&seq, &vab).map(Arc::new));
        }
        let Some(entry) = legaia_engine_system::music_labels::prot_entry_for_bgm_id(bgm_id) else {
            return Ok(None);
        };
        Ok(self.index.entry_bytes(entry).ok())
    }

    /// The tile board's quit-prompt lines (title, then the two rows), read
    /// off the field overlay's image (extraction entry `0897`) the way the
    /// render tail reads them out of its own data segment. `None` when the
    /// entry cannot be read. See [`legaia_engine_minigames::tile_board::prompt_strings`].
    pub fn tile_board_prompt_lines(&self) -> Option<[Vec<u8>; 3]> {
        let bytes = self.index.entry_bytes(897).ok()?;
        legaia_engine_minigames::tile_board::prompt_strings(&bytes)
    }

    /// The developer EVENT FLAG page's list projection, read off the field
    /// overlay's image (extraction entry `0897`) at `DAT_801F2E94`. Empty
    /// when the entry cannot be read. See [`legaia_engine_dev_menu::dev_menu_flags::flag_list_tags`].
    pub fn dev_flag_list_tags(&self) -> Vec<u8> {
        self.index
            .entry_bytes(legaia_engine_core::incense_notice::FIELD_OVERLAY_PROT_INDEX)
            .map(|b| legaia_engine_dev_menu::dev_menu_flags::flag_list_tags(&b))
            .unwrap_or_default()
    }

    /// The Incense wear-off notice's line while it is up: the field
    /// overlay's string at `0x801CF1A4` (extraction entry `0897`) with its
    /// `0xC2` item-name escape expanded through the live item names. `None`
    /// while no notice is shown or the entry cannot be read. See
    /// [`legaia_engine_core::incense_notice`].
    pub fn incense_notice_line(&self) -> Option<Vec<u8>> {
        if !self.world.incense_notice_shown() {
            return None;
        }
        let bytes = self
            .index
            .entry_bytes(legaia_engine_core::incense_notice::FIELD_OVERLAY_PROT_INDEX)
            .ok()?;
        let text = self.world.menu.text.as_ref();
        legaia_engine_core::incense_notice::notice_line(&bytes, |id| {
            text.and_then(|t| t.item_name(id)).map(str::to_string)
        })
    }

    /// The art-learned notice's two lines while it is up (op `49 09`, window
    /// record `9`): the field overlay's strings (extraction entry `0897`)
    /// with the character and art patched in and expanded. `None` while no
    /// notice is shown or the entry cannot be read. See
    /// [`legaia_engine_core::field_submode_screen::ART_NOTICE_STRING_VAS`].
    pub fn art_notice_lines(&self) -> Option<[Vec<u8>; 2]> {
        self.world.art_notice_shown()?;
        self.world.art_notice_lines(self.field_overlay_reader()?)
    }

    /// The Genesis Tree's Ra-Seru level notice while it is up (op `49 08`,
    /// window record `8`): each line with its pen. See
    /// [`legaia_engine_core::field_submode_screen::GenesisNotice`].
    pub fn genesis_notice_lines(
        &self,
    ) -> Option<Vec<legaia_engine_core::field_submode_screen::NoticeLine>> {
        self.world.genesis_notice()?;
        self.world
            .genesis_notice_lines(self.field_overlay_reader()?)
    }

    /// The field overlay's bytes (extraction entry `0897`) from a VA onward.
    fn field_overlay_reader(&self) -> Option<impl Fn(u32) -> Vec<u8> + use<>> {
        let bytes = self
            .index
            .entry_bytes(legaia_engine_core::incense_notice::FIELD_OVERLAY_PROT_INDEX)
            .ok()?;
        Some(move |va| {
            let va = legaia_engine_field::field_overlay::resolve_va(&bytes, va);
            va.checked_sub(legaia_engine_field::field_overlay::FIELD_OVERLAY_BASE)
                .and_then(|off| bytes.get(off as usize..))
                .map(<[u8]>::to_vec)
                .unwrap_or_default()
        })
    }

    /// First VAB-bearing entry in the scene, with the byte offset of the
    /// `pBAV` magic inside it. Mirrors the asset chain's "load the scene's
    /// bank before the first sound plays" pre-pass. Returns `None` when no
    /// VAB-tagged entry is in the scene.
    ///
    /// **The offset is not optional.** A `vab_entries` member is a
    /// [`SceneVabStream`](legaia_container_formats::scene_vab_stream) - a DATA_FIELD
    /// chunk stream whose chunk 0 carries the VAB's header part - so the
    /// entry begins with a 4-byte chunk header and the bank begins at `+4`
    /// (`docs/formats/vab.md`). No retail PROT entry begins with the magic
    /// itself, so a caller that parses this buffer at offset 0 gets an error,
    /// not a bank. Returning the pair makes that unmissable; the raw entry is
    /// still what comes back, because
    /// [`legaia_engine_audio::VabBank::upload`] resolves both the caller's
    /// base convention and the real VAG-body origin off this same buffer.
    pub fn scene_vab_bytes(&self) -> Result<Option<(Arc<Vec<u8>>, usize)>> {
        let Some(assets) = self.assets.as_ref() else {
            return Ok(None);
        };
        let Some(&entry_idx) = assets.vab_entries.first() else {
            return Ok(None);
        };
        let bytes = self.index.entry_bytes(entry_idx)?;
        let vab_off = legaia_container_formats::scene_vab_stream::detect(&bytes)
            .map(|s| s.vab_range().start)
            .with_context(|| {
                format!("PROT entry {entry_idx} is classed VAB-bearing but is not a VAB stream")
            })?;
        Ok(Some((bytes, vab_off)))
    }

    /// If the world has a pending dialog request and no panel is currently
    /// running, build an [`legaia_engine_dialog::dialog::OwnedDialogPanel`] resolved through
    /// the scene's MES container and return it. The caller drives the
    /// panel per-frame; when [`legaia_engine_dialog::dialog::OwnedDialogPanel::is_done`]
    /// reports true, the caller calls [`SceneHost::clear_dialog`] to
    /// release the field-VM script.
    ///
    /// Returns `None` when no dialog is pending or the scene has no MES
    /// container. The resolved request is left on the world; calling
    /// [`SceneHost::clear_dialog`] cleans it up when the user dismisses
    /// the box.
    pub fn open_pending_dialog(
        &mut self,
    ) -> Option<legaia_engine_dialog::dialog::OwnedDialogPanel> {
        let req = self.world.dialog.current.as_ref()?;
        // Placement-NPC / event dialogue carries its text inline (the field-VM
        // `0x3F` op's buffer); its `text_id` is a box-config id, not an MES
        // index, so it never resolves through the scene MES. Prefer the inline
        // text when present, falling back to the MES `text_id` lookup (used by
        // the message-table dialogue paths).
        if !req.inline.is_empty()
            && let Some(mut panel) =
                legaia_engine_dialog::dialog::OwnedDialogPanel::from_inline_dialog(&req.inline)
        {
            // The same name / number escape resolution the VM-dialogue
            // panels take (`World::dialog_substitutions`).
            panel.substitutions = self.world.dialog_substitutions(&req.inline);
            return Some(panel.opening_menu_at_wait());
        }
        let mes = self.assets.as_ref()?.mes.as_ref()?;
        legaia_engine_dialog::dialog::OwnedDialogPanel::from_scene_mes(mes, req.text_id)
    }

    /// Clear the world's pending dialog request. Call after the user
    /// dismisses the box (the field VM resumes the next frame).
    pub fn clear_dialog(&mut self) {
        self.world.dialog.current = None;
    }

    /// A held door's close, once routed: the decrescendo on the vsync the init
    /// reaches it (`0x801D6AC0`), the close once the floor is out. Returns the
    /// director calls made.
    ///
    /// REF: FUN_801D6704
    fn step_door_bgm_close(&mut self, director: &mut dyn BgmDirector) -> usize {
        use super::scene_entry::DoorBgmCloseStep as S;
        let hold = self.world.field_init_hold;
        let Some(door) = self.bgm_door_close.as_mut() else {
            return 0;
        };
        match door.step {
            S::Routed if hold <= door.ramp_left => {
                door.step = S::Ramping;
                director.decrescendo(super::BGM_DECRESCENDO_AMOUNT, FIELD_INIT_DECRESCENDO_TICKS);
                1
            }
            S::Ramping if hold <= door.close_left => {
                self.bgm_door_close = None;
                self.close_field_bgm_source(director);
                1
            }
            _ => 0,
        }
    }

    /// The field init's close of the field-BGM source: a track still walking
    /// toward its install loads with the init (unless the entry's own start
    /// replaces it), and the occupant is released unless it is the ending
    /// theme, which sounds from source 10.
    ///
    /// REF: FUN_801D6704 (0x801D7154..0x801D7170)
    fn close_field_bgm_source(&mut self, director: &mut dyn BgmDirector) {
        self.bgm_latched = None;
        if let Some(held) = self.pending_bgm_install.take() {
            self.pending_bgm_swap = Some(held);
        }
        if !self.bgm_ending_source {
            director.close_field_source();
        }
    }

    /// Drain the world's pending BGM events through `director`, resolving
    /// each `Bgm{text_id, sub_op}` into the right director hook. Mirrors
    /// the field-VM op `0x35` sub-op table - the arm table at `0x801CEE00`
    /// in the field overlay, indexed `sub - 1`: `1` = start (resolve SEQ
    /// bytes), `2` = pause (`0x801E0138`: set pause bit 1,
    /// `FUN_800266E0`), `3` = pause (`0x801E015C`: set pause bit 1,
    /// `FUN_80026740`), `4` = resume (`0x801E0180`: clear pause bit 1,
    /// `FUN_80026478` re-attaches the slot), `8` = re-attach + volume
    /// re-apply (`FUN_80019898`), `9` = start behind a load barrier, `10` =
    /// the unhalt-pause swap-commit ([`BgmDirector::unhalt_pause`]), and the
    /// engine's own [`super::BGM_SUB_OP_ENGINE_STOP`] = stop. Other sub-ops
    /// are passed through as no-ops (the host already surfaced them on the
    /// world's event queue for richer engines to consume).
    ///
    /// # Sub-ops 3 and 4 are a pause and a resume
    ///
    /// This router used to read `3` as a resume and `4` as a stop, the
    /// legacy labels. The arm bodies say otherwise: `3` sets the pause bit
    /// and stops the bound sequence's play flag (`FUN_80026740` ->
    /// `FUN_8006275C` raises channel flag `0x2`, the key-off pause), and `4`
    /// clears the pause bit and re-attaches the slot. So the most common
    /// control word in the disc-wide census after the start / commit pair -
    /// sub-op `4` - silenced the score in the port where retail brought it
    /// back. The re-attach `FUN_80026478` plays through `FUN_800628F0` mode
    /// `1`, which puts the read cursor on the score's start (`+0x4` into the
    /// cursor words) before it sets the play flag, whatever held the score.
    ///
    /// # Sub-op 9 selects, sub-op 0xA starts
    ///
    /// Sub-op 9 is the op a cutscene changes music with part-way through a
    /// scene. Its arm (field overlay `0x801E0224`) is a load barrier and then
    /// sub-op 1's own track select, plus sound-flag bit 0:
    ///
    /// ```text
    /// 801e0238  bne a0,v0,0x801dee4c  ; *0x8007BAB8 != *0x8007BA9C -> re-run this PC
    /// 801e0254  sw v0,-0x4538(a1)     ; *0x8007BAC8 = id   <-- sub-op 1's own store
    /// 801e0258  ori a0,a0,0x1         ; _DAT_8007B750 |= 1
    /// ```
    ///
    /// The select is not the start. The swap poller `FUN_800243F0` leaves the
    /// field-BGM source alone while bit 0 is up (`0x80024630..0x80024640`)
    /// and, once the load has settled, returns without installing while bit
    /// 0 is up and the commit's release-ack bit 4 is not
    /// (`0x800246D4..0x800246FC`). So between the select and the commit the
    /// outgoing track keeps the slot - a sub-op 5 armed in the window fades
    /// and stops *it* - and the incoming track is first heard after the
    /// commit. This host resolves the bytes at the select and holds them
    /// ([`SceneHost::pending_bgm_swap`]); the commit releases the occupant
    /// and starts them. A select the scene never commits is attached once the
    /// window ends (the MAN loader `FUN_8003AEB0` clears bit 0 and the poller
    /// installs what it holds), unless a start in the same drain replaces it.
    ///
    /// Reading sub-op 9 as "queue for the next scene entry" instead leaves a
    /// committed cutscene score silent in its own scene; starting it at the
    /// select plays it over the beat the script keeps for the outgoing one
    /// (`chapter2_garmel_pre_songi`: retail holds `2043` stopped and `2033`
    /// pending behind the commit).
    ///
    /// Returns the number of events that the director acted on. Call once
    /// per frame after [`SceneHost::tick`].
    pub fn route_bgm_events(&mut self, director: &mut dyn BgmDirector) -> Result<usize> {
        let mut acted = 0usize;
        let mut leftover = Vec::new();
        let mut started_this_drain = false;
        // A start attached on arrival this drain (no swap walk: the field
        // init's install slice), which a later word of the same drain can
        // still take back - retail's poller reads the word once, after the
        // slice.
        let mut attached_this_drain = false;
        acted += self.step_door_bgm_close(director);
        for ev in self.world.drain_field_events() {
            // An explicit restart: the slot is torn down first, so the start
            // behind it loads the track afresh even where it is the one
            // sounding (the director's same-track suppression and the
            // poller's latch both stand for every other start).
            let ev = match ev {
                legaia_engine_field::field_events::FieldEvent::Bgm { text_id, sub_op }
                    if sub_op == super::BGM_SUB_OP_ENGINE_RESTART =>
                {
                    director.stop();
                    self.bgm_latched = None;
                    legaia_engine_field::field_events::FieldEvent::Bgm { text_id, sub_op: 1 }
                }
                ev => ev,
            };
            match ev {
                // An expansion pack's start: a pack track (resolved against
                // the pack, never the music bank), or a retail track that
                // cross-fades. Only a pack raises either.
                legaia_engine_field::field_events::FieldEvent::Bgm { text_id, sub_op }
                    if matches!(sub_op, 1 | super::BGM_SUB_OP_ENGINE_FADE)
                        && (sub_op == super::BGM_SUB_OP_ENGINE_FADE
                            || legaia_engine_expansion::audio::is_pack_track(text_id)) =>
                {
                    let fade = if sub_op == super::BGM_SUB_OP_ENGINE_FADE {
                        self.world.expansion.audio.fade_frames
                    } else {
                        0
                    };
                    self.bgm_track_word = Some(text_id);
                    self.pending_bgm_swap = None;
                    self.pending_bgm_install = None;
                    self.bgm_latched = None;
                    if legaia_engine_expansion::audio::is_pack_track(text_id) {
                        let pack = self.world.expansion.pack.clone();
                        let clip = pack
                            .as_deref()
                            .and_then(|p| legaia_engine_expansion::audio::track_clip(p, text_id));
                        match clip {
                            Some(clip) => director.start_pack_track(text_id, clip, fade),
                            None => {
                                log::warn!("expansion: no pack track for music id {text_id:#06x}")
                            }
                        }
                    } else if let Some(entry) =
                        self.music_bank_entry_bytes(super::bgm_bank_id(text_id))?
                    {
                        director.start_owned_vab_faded(text_id, &entry, fade);
                        self.bgm_ending_source = false;
                    }
                    started_this_drain = true;
                    acted += 1;
                }
                legaia_engine_field::field_events::FieldEvent::Bgm { text_id, sub_op } => {
                    match sub_op {
                        // A start under sound-flag bit 2: the poller latches
                        // the request onto the loaded index and loads nothing,
                        // so the slot keeps sounding what it held.
                        super::BGM_SUB_OP_ENGINE_LATCH => {
                            self.bgm_track_word = Some(text_id);
                            self.pending_bgm_swap = None;
                            self.pending_bgm_install = None;
                            self.bgm_latched = Some(text_id);
                            acted += 1;
                        }
                        // A start of the id the poller latched: requested and
                        // loaded index agree (`0x80024584`), nothing moves.
                        1 | 9 if self.bgm_latched == Some(text_id) => {
                            self.bgm_track_word = Some(text_id);
                            self.pending_bgm_swap = None;
                        }
                        // 1 = start; 9 = select behind the commit (see the
                        // doc comment above).
                        1 | 9 => {
                            // Both arms store the id into `_DAT_8007BAC8` before
                            // anything resolves it, the park sentinel included.
                            self.bgm_track_word = Some(text_id);
                            // A later request replaces a held one (the poller
                            // re-reads the word on every call).
                            self.pending_bgm_swap = None;
                            self.pending_bgm_install = None;
                            // Past a latch the slot still holds the earlier
                            // track; the poller's teardown (`0x80024648..`)
                            // releases it and the load starts this one afresh,
                            // even where the two are the same score. A sub-op
                            // 9 defers that teardown to its commit.
                            if self.bgm_latched.take().is_some() && sub_op == 1 {
                                director.stop();
                            }
                            // A park behind a start in the same install
                            // slice: the field init's poller loop runs after
                            // the slice (`FUN_801D6704`, `0x801D72D4..0x801D7320`)
                            // and reads only the park, which loads nothing
                            // (`0x8002454C..0x80024560`), so the start never
                            // sounded and the slot keeps what the init's close
                            // left it. `juui1`'s entry starts `2011` and,
                            // arriving through `conc2`'s vortex (`0x445` up),
                            // parks; retail's `juui1_vortex_*` states sound
                            // nothing under the word `4096`.
                            // REF: FUN_800243F0, FUN_801D6704
                            // A picked scene's own start stays: the picker
                            // plays the scene's track where a door would
                            // bring one (`FieldVmState::picker_start_kept`).
                            if text_id == legaia_engine_core::world::BGM_PARK_SENTINEL
                                && std::mem::take(&mut attached_this_drain)
                                && !self.world.field_vm.picker_start_kept
                            {
                                director.stop();
                                acted += 1;
                            }
                            // Every track brings its own VAB. A scene-local id
                            // loads retail's fallback track, not a scene bank
                            // (`SCENE_LOCAL_BGM_FALLBACK_ID`); the id itself is
                            // kept so the director's same-track suppression
                            // compares what retail's `_DAT_8007BAB8` does.
                            if let Some(entry) =
                                self.music_bank_entry_bytes(super::bgm_bank_id(text_id))?
                            {
                                self.world.set_bgm_install_cycles(
                                    legaia_engine_system::chunk_install::install_cycles(&entry),
                                );
                                if sub_op == 9 {
                                    self.pending_bgm_swap = Some((text_id, entry));
                                } else if self.world.audio.bgm_swap_in_flight() {
                                    // A mid-scene start: the poller's stage 2
                                    // tears the slot down a few frames in
                                    // (`0x80024648..0x8002465C`) and stage 6
                                    // attaches the new track a settle and a
                                    // read after the start.
                                    director.stop();
                                    self.bgm_ending_source = false;
                                    self.pending_bgm_install = Some((text_id, entry));
                                } else {
                                    director.start_owned_vab(text_id, &entry);
                                    self.bgm_ending_source = u32::from(text_id)
                                        == legaia_engine_system::mode_entry_init::FIELD_BGM_TWO_PART_ID;
                                    attached_this_drain = sub_op == 1;
                                }
                                acted += 1;
                            }
                            started_this_drain |= sub_op == 1;
                        }
                        // 2 / 3 both set pause bit 1 (`0x801E0138`,
                        // `0x801E015C`), 2 through the stop that rewinds the
                        // score whole; 4 clears it and re-attaches the slot
                        // (`0x801E0180`).
                        2 => {
                            director.stop_source();
                            acted += 1;
                        }
                        3 => {
                            director.pause();
                            acted += 1;
                        }
                        4 => {
                            director.resume();
                            acted += 1;
                        }
                        // 5 = the timed release (`FUN_800267A8`): the world
                        // armed its deadline when the op ran; the director
                        // fades the field-BGM source's occupant over it. The
                        // ending theme sounds from source 10, which the arm
                        // does not address.
                        // REF: FUN_800267A8
                        5 => {
                            if !self.bgm_ending_source {
                                director.timed_release_fade(text_id as i16);
                            }
                            // Consumed here: a word put back on the queue
                            // is routed again by the next drain, which would
                            // re-arm the fade.
                            acted += 1;
                        }
                        super::BGM_SUB_OP_ENGINE_DECRESCENDO => {
                            director.decrescendo(super::BGM_DECRESCENDO_AMOUNT, i32::from(text_id));
                            acted += 1;
                        }
                        super::BGM_SUB_OP_ENGINE_STOP => {
                            self.bgm_latched = None;
                            self.bgm_ending_source = false;
                            director.stop();
                            acted += 1;
                        }
                        // The field init's close of the field-BGM source: it
                        // releases the occupant unless that is the ending
                        // theme, which sounds from source 10 and outlives
                        // every vignette's init.
                        super::BGM_SUB_OP_ENGINE_FIELD_CLOSE => {
                            // Under a door's load the close waits for the
                            // init's own clock, behind the decrescendo the
                            // init starts as the map reads
                            // (`FUN_80062004(source, level, 0x78)` at
                            // `0x801D6AC0`). The wait is the host's, not the
                            // queue's: a play host's own drain drops what
                            // this one puts back.
                            if let Some(door) = self.bgm_door_close.as_mut()
                                && door.step == super::scene_entry::DoorBgmCloseStep::Waiting
                                && self.world.field_init_hold > door.close_left
                                && !self.bgm_ending_source
                            {
                                door.step = super::scene_entry::DoorBgmCloseStep::Routed;
                                self.step_door_bgm_close(director);
                            } else {
                                self.bgm_door_close = None;
                                self.close_field_bgm_source(director);
                            }
                            acted += 1;
                        }
                        8 => {
                            // FUN_80019898: re-attach the BGM sound source and
                            // re-apply the field volume global (DAT_8007B6EC).
                            director
                                .reattach_volume(super::bgm_reattach_volume(self.bgm_volume_raw));
                            acted += 1;
                        }
                        // Sub-op 0xA - the unhalt-pause swap-commit (retail arm
                        // 0x801E0264: wait on _DAT_8007B750 bit 3, release the
                        // paused slot via FUN_800266E0 + FUN_80026520, set the
                        // release-ack bit 4, clear the pause bit 1). The wait is
                        // on the resolver's load-settle bit, which this
                        // synchronous host satisfies on arrival - same reasoning
                        // as sub-op 9's barrier above - so the commit routes
                        // immediately.
                        // REF: FUN_800266E0 (the detach half of the commit)
                        // REF: FUN_80026520 (the close half; both are subsumed by
                        // the director's release of its paused source)
                        10 => {
                            match self.pending_bgm_swap.take() {
                                // The commit releases the outgoing occupant
                                // (`FUN_800266E0` + `FUN_80026520`) and the
                                // poller attaches the held select.
                                Some((id, entry)) => {
                                    director.stop();
                                    self.bgm_ending_source = false;
                                    if self.world.audio.bgm_swap_in_flight() {
                                        // The release-ack lets the poller
                                        // past its stage-4 stall; stages 5
                                        // and 6 install and attach.
                                        self.pending_bgm_install = Some((id, entry));
                                    } else {
                                        director.start_owned_vab(id, &entry);
                                    }
                                    started_this_drain = true;
                                }
                                None => director.unhalt_pause(),
                            }
                            acted += 1;
                        }
                        _ => {
                            // Other sub-ops (6/7/11) are control words -
                            // surface them back on the queue for richer engines.
                            leftover.push(legaia_engine_field::field_events::FieldEvent::Bgm {
                                text_id,
                                sub_op,
                            });
                        }
                    }
                }
                other => leftover.push(other),
            }
        }
        // The poller's stage 6 ran: attach the start it was walking - unless
        // the script holds the slot paused. Stage 6 tests pause bit 1 and
        // skips the re-attach under it (`andi v0,v0,0x2` / `bne` at
        // `0x8002479C..0x800247A0`, around `jal 0x80026478`), so the
        // installed score stays silent until the script's own sub-op 4
        // replays it from the top. `vozz` `P1[7]`, the Genesis Tree's
        // revival, starts `2035` with `35 F3 07 01`, pauses the slot with
        // `35 00 00 02` in the same slice, waits for the burst and replays it
        // with `35 00 00 04`; attached regardless, the theme started at the
        // install and restarted at the replay. The port's director holds the
        // install as retail's slot does: attached, then paused before any
        // sample is mixed, and the replay rewinds it.
        // REF: FUN_800243F0 (stage 6, 0x80024790..0x800247C4), FUN_80026478
        if self.world.take_bgm_install_due()
            && let Some((id, entry)) = self.pending_bgm_install.take()
        {
            director.start_owned_vab(id, &entry);
            if self.world.audio.bgm_script_paused() {
                director.pause();
            }
            self.bgm_ending_source =
                u32::from(id) == legaia_engine_system::mode_entry_init::FIELD_BGM_TWO_PART_ID;
            acted += 1;
        }
        // The window ended with the select uncommitted (a scene load cleared
        // bit 0): the poller installs what it holds.
        if !self.world.audio.start_pending_commit()
            && let Some((id, entry)) = self.pending_bgm_swap.take()
            && !started_this_drain
        {
            director.start_owned_vab(id, &entry);
            self.bgm_ending_source = false;
            acted += 1;
        }
        // Restore non-BGM (and unhandled-BGM) events so engine layers that
        // also consume them aren't shorted by this routing pass.
        self.world.pending_field_events.extend(leftover);
        Ok(acted)
    }
}

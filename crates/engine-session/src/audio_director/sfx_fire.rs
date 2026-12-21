//! Firing SFX: the explicit voice-attribute key-on, the scheduler queue and
//! its per-frame drain, the ring ops, and the field / battle / world cue
//! routers.

use super::*;

impl<S: AudioSink> AudioDirector<S> {
    /// Key one voice from an explicit
    /// [`VoiceAttr`](legaia_engine_audio::VoiceAttr) set - the shape retail's
    /// `FUN_80065034` takes, and the one a caller that already holds the
    /// program / tone / note / volume needs. The catalog path
    /// ([`Self::enqueue_sfx`]) is for a cue that names itself by id.
    ///
    /// The Muscle Dome's between-leg tally roll is the live caller: its per-
    /// lane cue (`FUN_801D1288`) resolves a full attr set rather than a cue
    /// id, so nothing in the id-keyed path could sound it.
    ///
    /// `vab_id` picks the bank the way retail's does - it is a **VAB id**, and
    /// this director resolves it as an SFX slot, falling back to the active
    /// scene BGM bank when that slot has nothing staged (the same fallback
    /// [`Self::tick_sfx_frame`] uses on a disc-free boot). Returns whether a
    /// voice keyed on.
    pub fn key_on_voice_attr(&mut self, attr: legaia_engine_audio::VoiceAttr) -> bool {
        if self.undrawn {
            return false;
        }
        let slot = u8::try_from(attr.vab_id).unwrap_or(0);
        let Some(vab) = self
            .sfx_vabs
            .get(&slot)
            .or_else(|| self.bank.as_ref().filter(|_| !self.sfx_evicted))
        else {
            return false;
        };
        self.audio
            .with_spu(|spu| legaia_engine_audio::key_on_voice_attr(&attr, spu, vab))
    }

    /// Queue a one-shot sound cue to fire `frames` after this call (the
    /// strike's `timing_frames`). `id` is the [`SfxBank`] descriptor id
    /// directly (the art-record `HitCue::kind`), played without
    /// `classify_cue`. `actor` / `target` ride along for HUD context.
    pub fn enqueue_sfx(&mut self, id: u16, frames: u16, actor: u8, target: u8) {
        self.commands
            .push(super::AudioCommand::SfxEnqueue(id, frames));
        self.sfx_sched
            .enqueue(PendingCue::new(id, frames).with_actors(actor, target));
    }

    /// Queue a screen's blip - a pause-menu cursor / confirm / cancel, a
    /// shop's, the inn prompt's - the one routing both hosts use: on the
    /// delay scheduler at zero delay, as retail writes the cue into its ring
    /// and the frame's drainer keys it. It sounds at the tick's scheduler
    /// step ([`Self::tick_sfx_frame`]: the overlay step under a screen that
    /// freezes the field, the audio frame otherwise), with every other cue
    /// due that tick, and ages nothing already queued.
    pub fn queue_ui_cue(&mut self, cue: u16) {
        self.enqueue_sfx(cue, 0, 0, 0);
    }

    /// Advance the SFX scheduler one frame and fire any matured cue through
    /// the SPU ([`Self::fire_batch`]). Call once per simulation tick so
    /// delayed cues advance even when none are enqueued that frame.
    pub fn tick_sfx_frame(&mut self) -> SfxFrameReport {
        let batch = self.sfx_sched.tick_frame();
        for cue in &batch.fired {
            self.commands.push(super::AudioCommand::SfxDue(cue.id));
        }
        for &id in &batch.ring {
            self.commands.push(super::AudioCommand::RingDue(id));
        }
        self.fire_batch(&batch)
    }

    /// Fire one cue **now**, without ticking the scheduler: a UI blip sounded
    /// on the frame of the press must not age every other queued cue a frame
    /// per blip ([`SfxFireBatch::immediate`]).
    pub fn fire_now(&mut self, id: u16) -> SfxFrameReport {
        self.commands.push(super::AudioCommand::SfxNow(id));
        self.fire_batch(&SfxFireBatch::immediate(id))
    }

    /// Fire one **ring** id now, without ticking the scheduler: the drainer's
    /// id split ([`Self::fire_batch`]'s ring half), for a host whose producer
    /// is not on a per-frame ring tick. The minigames page's event-raised cues
    /// are the caller: a runtime-bank id (`>= 0x200`) has no leg through
    /// [`Self::fire_now`], which reads the `0x100+` band as a CD-XA voice.
    pub fn fire_ring_now(&mut self, id: i16) -> SfxFrameReport {
        self.commands.push(super::AudioCommand::RingDue(id));
        self.fire_batch(&SfxFireBatch {
            ring: vec![id],
            ..SfxFireBatch::default()
        })
    }

    /// Fire one batch through the SPU. Each cue resolves against the
    /// resident SFX bank **its own `+4` category names**
    /// ([`Self::sfx_vab_for_cue`]) - the retail path, where `FUN_80065034`
    /// repoints the current-bank globals at the cue's slot before the program
    /// lookup - and falls back to the active scene BGM bank ([`Self::bank`])
    /// when nothing is staged at all (the disc-free boot). A cue is silently
    /// dropped when no bank is staged, its id isn't in the descriptor bank, its
    /// program / tone isn't resident, or no SPU voice is free (matching the
    /// retail "no voice / no program -> skip" behaviour). The report counts the
    /// ring cues that came due and the voice-leg cues declined whether or not
    /// anything keyed, so a host can tell a silent source from an absent one.
    fn fire_batch(&mut self, batch: &SfxFireBatch) -> SfxFrameReport {
        let mut report = SfxFrameReport {
            ring_due: batch.ring.clone(),
            ..SfxFrameReport::default()
        };
        if self.undrawn {
            return report;
        }
        // The queue is a `u16` because the battle cue space is - the action
        // SM's cast cues run to `0x20E` - while the SFX descriptor table is
        // `0x00..=0x63`. Truncating with `as u8` did not make an out-of-band
        // cue silent, it made it play the **wrong** descriptor: `0x20C`
        // became `0x0C`, `0x118` became `0x18`, and every one of those is a
        // populated entry. Classify instead, exactly as `FUN_8004FCC8` does.
        //
        // Only the `Voice` band is re-routed here. The `Ring` band's `id - 1`
        // resolution below `0x40` is retail's (`route_sfx_cue`'s low leg) but
        // the producers feed this queue an art-record `HitCue::kind` / a menu
        // descriptor id the bank is already indexed by, so applying it would
        // silently move every cue that works today. Left as an open thread
        // rather than changed without an oracle.
        let mut descriptors: Vec<(u16, u8)> = Vec::with_capacity(batch.fired.len());
        for cue in &batch.fired {
            match legaia_engine_audio::classify_cue(u32::from(cue.id)) {
                legaia_engine_audio::CueDispatch::Voice {
                    channel, submode, ..
                } => {
                    // A streamed CD-XA voice, not an SPU descriptor. No
                    // producer feeds this queue such ids: the `FUN_801F3990`
                    // cast-cue band (the item-use voice) and the cast
                    // module's head cue both resolve at the world into the
                    // `(clip, channel, dur)` channel `play_xa_clip` plays, so
                    // a voice id here is a stray and is declined.
                    log::debug!(
                        "battle cue {:#06x} is a CD-XA voice (clip channel {channel:#04x} \
                         submode {submode}) on the SFX queue; declined",
                        cue.id
                    );
                    report.voice_declined += 1;
                }
                // A `Ring` id out of the descriptor space could only come
                // from a `0` cue wrapping to `0xFFFF`; keying descriptor
                // `0xFF` is a no-op in every bank.
                legaia_engine_audio::CueDispatch::Ring { .. } => {
                    descriptors.push((cue.id, cue.id.min(0xFF) as u8))
                }
            }
        }
        if (batch.ring.is_empty() && descriptors.is_empty())
            || (self.sfx_vabs.is_empty() && self.bank.is_none())
        {
            for &id in &batch.ring {
                self.silent_ring.push(id);
            }
            return report;
        }
        let bank = &self.sfx_bank;
        // Resolve the ring's ids before borrowing the SPU: below `0x200` a
        // static-table id keyed through its category's bank, at or above it a
        // runtime row keyed through the bank its own `+4` category names.
        let ring: Vec<(u16, RingFire<'_>)> = batch
            .ring
            .iter()
            .filter_map(|&id| {
                let fire = match u8::try_from(id) {
                    Ok(small) => RingFire::Static(small, self.sfx_vab_for_cue(small)?),
                    Err(_) => {
                        let row = legaia_engine_core::world::runtime_sfx_descriptor_in(
                            &self.runtime_sfx_bundle,
                            id,
                        )?;
                        // No fallback: a runtime row's program indexes the
                        // bank its category names, and no other bank.
                        RingFire::Runtime(row, self.sfx_vab_for_category(row[4])?)
                    }
                };
                Some((id as u16, fire))
            })
            .collect();
        // The cue's category picks its bank; a closed slot is silent, and
        // with nothing staged the scene BGM VAB stands in.
        let queued: Vec<(u16, u8, &VabBank)> = descriptors
            .iter()
            .filter_map(|&(queued_id, id)| Some((queued_id, id, self.sfx_vab_for_cue(id)?)))
            .collect();
        let fired = &mut report.fired;
        self.audio.with_spu(|spu| {
            for (id, fire) in &ring {
                let (sustained, voice) = match fire {
                    RingFire::Static(small, vab) => (
                        bank.get(*small).is_some_and(|e| e.sustained),
                        bank.play_one_shot(*small, spu, vab),
                    ),
                    RingFire::Runtime(row, vab) => {
                        (row[3] & 0x20 != 0, bank.play_descriptor(row, spu, vab))
                    }
                };
                if sustained {
                    bank.latch_sustained_cue(i32::from(*id as i16));
                }
                if let Some(v) = voice {
                    fired.push((*id, v));
                }
            }
            for &(queued_id, id, vab) in &queued {
                if let Some(voice) = bank.play_one_shot(id, spu, vab) {
                    fired.push((queued_id, voice));
                }
            }
        });
        // Every ring cue that came due and keyed nothing, in batch order (an
        // id the batch carries twice is silent as often as it fell short).
        // A mask over `fired` marks the keys already paired: no allocation.
        let mut used: u64 = 0;
        for &id in &batch.ring {
            let hit = report
                .fired
                .iter()
                .enumerate()
                .take(64)
                .position(|(i, &(k, _))| used & (1 << i) == 0 && k == id as u16);
            match hit {
                Some(i) => used |= 1 << i,
                None => self.silent_ring.push(id),
            }
        }
        report
    }

    /// Re-check the tail borrowers against the live track's sample end and
    /// forget the ones it overran ([`BgmTail::observe_bgm_end`]). Runs after
    /// every track upload; idempotent.
    ///
    /// A borrower's sample can still be sounding when the track lands on it:
    /// a side-band one-shot keyed just before the scene's track loads, as
    /// `rikuroa`'s post-Caruban beat keys cue `0x20D` and then starts its
    /// track. Retail's banks have bases of their own, so there the
    /// sample plays out to its end flag; here the voice would read the
    /// track's instruments instead, and a looped one holds forever. Each
    /// such voice is remembered against the span, for the re-stage to move
    /// ([`Self::park_tail_bank`]) or the frame's end to cut
    /// ([`Self::settle_evicted_voices`]).
    pub(super) fn observe_track(&mut self) {
        let end = legaia_engine_audio::bgm_tail::track_end(self.bank.as_ref());
        for b in self.tail.observe_bgm_end_spans(end) {
            self.sfx_vabs.remove(&b.slot);
            if b.slot == 8 {
                self.audio.with_spu(|spu| spu.ram.clear_tail_alias());
            }
            let voices = self.audio.with_spu(|spu| {
                let mask = spu.voices_reading(b.base..b.end);
                (0..spu.voices.len())
                    .filter(|&i| mask & (1 << i) != 0)
                    .map(|i| (i, spu.voices[i].key_on_count()))
                    .collect::<Vec<_>>()
            });
            if !voices.is_empty() {
                self.tail_evicted.push((b, voices));
            }
        }
    }

    /// The voices of an evicted borrower ([`Self::observe_track`]) that are
    /// still the ones it keyed - not re-keyed since - and still read from its
    /// old span, as a mask.
    fn evicted_mask(
        spu: &legaia_engine_audio::Spu,
        span: &TailBorrow,
        voices: &[(usize, u32)],
    ) -> u32 {
        voices
            .iter()
            .filter(|&&(i, keyed)| {
                spu.voices[i].key_on_count() == keyed
                    && spu.voices[i].reads_from(span.base..span.end)
            })
            .fold(0, |m, &(i, _)| m | (1 << i))
    }

    /// Move the voices an eviction of `slot` left sounding onto the bank just
    /// re-staged in `base..end` - the same samples, moved up the tail. A
    /// different bank in the slot (a span of another size) moves nothing; its
    /// voices are cut with the frame's end.
    pub(super) fn rebase_evicted_voices(&mut self, slot: u8, base: u32, end: u32) {
        let (moved, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.tail_evicted)
            .into_iter()
            .partition(|(b, _)| b.slot == slot && b.end - b.base == end - base);
        self.tail_evicted = kept;
        for (b, voices) in moved {
            self.audio.with_spu(|spu| {
                let mask = Self::evicted_mask(spu, &b, &voices);
                spu.rebase_voices(mask, b.base..b.end, base);
            });
        }
    }

    /// Cut every voice still reading a borrower span a track overran and no
    /// re-stage moved: its sample is gone, and what the voice reads now is
    /// the track's. Runs once the frame's SFX routing has re-staged what it
    /// will.
    pub(super) fn settle_evicted_voices(&mut self) {
        for (b, voices) in std::mem::take(&mut self.tail_evicted) {
            self.audio.with_spu(|spu| {
                let mask = Self::evicted_mask(spu, &b, &voices);
                spu.cut_voices(mask);
            });
        }
    }

    /// Silence SPU voices the field init tears down: volume `0`, then key
    /// off, so the release runs unheard (`FUN_800657D0(v, 0, 0)` +
    /// `FUN_800653C8(v)`, `FUN_801D6704` `0x801D6BB0..0x801D6BDC`).
    // REF: FUN_800657D0, FUN_800653C8
    pub fn mute_sfx_voices(&mut self, voices: &[u8]) {
        let voices: Vec<usize> = voices
            .iter()
            .filter(|&&v| v < 24)
            .map(|&v| v as usize)
            .collect();
        if voices.is_empty() {
            return;
        }
        self.audio.with_spu(|spu| {
            for &v in &voices {
                spu.voices[v].vol_left = 0;
                spu.voices[v].vol_right = 0;
                spu.voices[v].key_off();
            }
        });
    }

    /// Key off SPU voices a field-VM op stopped (`FUN_800653C8`, the side-band
    /// teardown's top two).
    // REF: FUN_800653C8
    pub fn stop_sfx_voices(&mut self, voices: &[u8]) {
        let mask = voices
            .iter()
            .filter(|&&v| v < 24)
            .fold(0u32, |m, &v| m | (1 << v));
        if mask != 0 {
            self.audio.with_spu(|spu| spu.key_off_mask(mask));
        }
    }

    /// Replay the world's SFX ring producer calls onto the retail ring half
    /// of the scheduler, and install the step the ring ages by per
    /// [`Self::tick_sfx_frame`] - the vsyncs one call spans (retail ages by
    /// `DAT_1F800393` once per game tick of that many vsyncs; a host that
    /// ticks per vsync ages by 1). Call once per sim tick, after the world tick and
    /// before [`Self::tick_sfx_frame`] - the order retail's frame runs the
    /// producers and the drainer in.
    // REF: FUN_80035B50, FUN_80035BAC, FUN_80035BD0
    pub fn apply_sfx_ring_ops(&mut self, ops: &[SfxRingOp], frame_step: u8) {
        self.sfx_sched.set_frame_step(frame_step);
        for op in ops {
            match *op {
                // In a fight the command flow's blips go through the battle
                // funnel `FUN_8004FCC8` too. The item and magic lists' own
                // (`FUN_80032A44`) take the field cursor in retail; nothing
                // else is pushed on their frames.
                SfxRingOp::Push(id) if self.sfx_in_battle == Some(true) => {
                    self.sfx_sched.push_battle_ring_cue(id);
                }
                SfxRingOp::Push(id) => {
                    self.sfx_sched.push_ring_cue(id);
                }
                SfxRingOp::PushUnlessSustained { id, key } => {
                    if self.sfx_bank.sustained_cue() != key {
                        self.sfx_sched.push_battle_ring_cue(id);
                    }
                }
                SfxRingOp::SetLastDelay(d) => self.sfx_sched.set_ring_cue_delay(d),
                SfxRingOp::ReplaceLast(id) => self.sfx_sched.replace_ring_cue(id),
                SfxRingOp::WriteSlot(slot, id) => self.sfx_sched.write_ring_slot(slot.into(), id),
                SfxRingOp::ArmSlot(slot, id, delay) => {
                    self.sfx_sched
                        .arm_ring_slot(slot.into(), id, i32::from(delay))
                }
                SfxRingOp::ReleaseSustained => {
                    self.release_sustained_sfx();
                }
                SfxRingOp::HoldDrain => self.sfx_sched.hold_ring_drain(),
            }
        }
    }

    /// Stand the battle ring's write cursor (`ctx[+0x9]`) on a state's: a
    /// replay from the battle's entry pushed another count of cues.
    /// Harness-only.
    pub fn seat_battle_ring_cursor(&mut self, cursor: u8) {
        self.sfx_sched.set_battle_ring_cursor(cursor);
    }

    /// The sustained-cue teardown `FUN_80017910` over the live voices: key
    /// off the run the drainer holds from voice 7 and clear its count
    /// ([`legaia_engine_audio::SfxBank::release_sustained`]). Returns how
    /// many voices it released.
    // REF: FUN_80017910
    pub fn release_sustained_sfx(&mut self) -> u8 {
        self.commands.push(super::AudioCommand::SfxReleaseSustained);
        let bank = &self.sfx_bank;
        self.audio.with_spu(|spu| bank.release_sustained(spu))
    }

    /// Mirror the field-side SFX sources the ring's cues resolve against:
    /// the scene's prescript bundle (the runtime descriptor rows, cue ids
    /// `>= 0x200`) and the side-band bank the scripts' op-`0x36` sub-`1`
    /// requests hold in VAB slot `3`. `side_band` is
    /// [`legaia_engine_core::world::World::side_band_bank`] in a field-family
    /// mode and `None` elsewhere - retail has slot 3 open only in the field
    /// (`docs/formats/sfx-table.md`). `field_family` says the world is in such
    /// a mode, where the field init `FUN_801D6704` has closed slot `11`
    /// (`0x801D68B4`), so a parked reward bank is dropped. `read_entry` reads
    /// an extraction-frame PROT entry. The bank is staged behind the BGM, in
    /// the free tail of its region, the way the reward bank is; the
    /// residency rule and the retry memo are [`BgmTail`]'s.
    // REF: FUN_800243F0, FUN_8001E54C, FUN_801D6704
    pub fn sync_field_sfx(
        &mut self,
        bundle: &[u8],
        field_family: bool,
        side_band: Option<SideBandBank>,
        read_entry: impl FnOnce(u32) -> Option<Vec<u8>>,
    ) {
        if self.runtime_sfx_bundle.as_slice() != bundle {
            self.runtime_sfx_bundle = bundle.to_vec();
        }
        // The drainer rolls one-shots over voices 23..=22 in the field and
        // 23..=20 elsewhere (`FUN_80016B6C`).
        self.sfx_bank.set_field_family(field_family);
        if field_family && let Some(slot) = self.tail.drop_reward() {
            self.sfx_vabs.remove(&slot);
        }
        // A scene switch's fade is still cutting the old scene's voices, some
        // of them reading the side-band bank this would replace: the next
        // scene's bank waits for the cut ([`Self::begin_scene_switch`]).
        if self.scene_switch_holding() {
            return;
        }
        self.observe_track();
        let Some(want) = side_band else {
            if let Some(slot) = self.tail.drop_side_band() {
                self.sfx_vabs.remove(&slot);
            }
            return;
        };
        if !self.tail.begin_side_band_attempt(want) {
            return;
        }
        if let Some(slot) = self.tail.drop_side_band() {
            self.sfx_vabs.remove(&slot);
        }
        let Some(bytes) = read_entry(want.prot_entry) else {
            log::debug!("side-band bank PROT {} unreadable", want.prot_entry);
            return;
        };
        match self.park_tail_bank(want.slot, &bytes) {
            Some(borrow) => {
                self.tail.commit_side_band(want, borrow);
                log::debug!(
                    "side-band bank {} (PROT {}) staged in slot {} behind the BGM",
                    want.request,
                    want.prot_entry,
                    want.slot
                );
            }
            None => log::debug!(
                "side-band bank {} (PROT {}) does not fit behind the BGM",
                want.request,
                want.prot_entry
            ),
        }
    }

    /// Keep the battle's `monster.snd` banks staged - `want` is
    /// [`legaia_engine_core::world::World::battle_monster_sound_banks`]
    /// (`(VAB slot, bank index)` in load order, empty outside battle),
    /// `read_archive` reads PROT 891. Retail's battle scene loader
    /// `FUN_800520F0` streams them into slots `7` / `8` at their own SPU
    /// bases; the port parks them behind the BGM like the reward bank, the
    /// same distance apart
    /// ([`legaia_engine_audio::bgm_tail::BgmTail::place_monsters`]), and
    /// drops them when the battle ends. A
    /// request that does not fit is not re-read until the free tail moves.
    // REF: FUN_800520F0, FUN_8003E104
    pub fn sync_battle_monster_banks(
        &mut self,
        want: &[(u8, u16)],
        read_archive: impl FnOnce() -> Option<std::sync::Arc<Vec<u8>>>,
    ) {
        self.observe_track();
        let parked = self.tail.monsters().map(|(k, _)| k.clone());
        if parked.as_deref() == Some(want) {
            return;
        }
        if parked.is_some() {
            for slot in self.tail.drop_monsters() {
                self.sfx_vabs.remove(&slot);
            }
            self.audio.with_spu(|spu| spu.ram.clear_tail_alias());
        }
        let key: legaia_engine_audio::bgm_tail::MonsterBankKey = want.to_vec();
        if key.is_empty() || !self.tail.begin_monster_attempt(&key) {
            return;
        }
        let Some(archive) = read_archive() else {
            log::debug!("monster.snd (PROT 891) unreadable");
            return;
        };
        let banks: Vec<(u8, u16, &[u8], psx_vab::VabReport)> = want
            .iter()
            .filter_map(|&(slot, bank)| {
                self.sfx_vabs.remove(&slot);
                let parsed = legaia_container_formats::vab_multi_bank::bank_bytes(
                    &archive,
                    usize::from(bank),
                )
                .and_then(|bytes| Some((bytes, psx_vab::parse(bytes, 4).ok()?)));
                if parsed.is_none() {
                    log::debug!("monster.snd bank {bank} absent");
                }
                let (bytes, report) = parsed?;
                Some((slot, bank, &bytes[4..], report))
            })
            .collect();
        // The two go at retail's distance and in retail's load order, so of
        // two banks that overlap the later one keeps the shared bytes.
        let sizes: Vec<(u8, u32)> = banks
            .iter()
            .map(|(slot, _, _, r)| (*slot, legaia_engine_audio::spu_layout::vab_body_bytes(r)))
            .collect();
        let bases = self.tail.place_monsters(&sizes);
        for ((slot, bank, body, report), base) in banks.iter().zip(bases) {
            let (slot, bank) = (*slot, *bank);
            match base {
                Some(base) => {
                    let borrow = self.upload_tail_bank(slot, base, report, body);
                    self.tail.commit_monster(&key, borrow);
                    log::debug!("monster.snd bank {bank} staged in slot {slot} behind the BGM");
                }
                None => log::debug!("monster.snd bank {bank} does not fit behind the BGM"),
            }
        }
    }

    /// One tick of the world's field-side SFX sources, in the order both
    /// hosts run them after the world tick: the ring producer calls replayed
    /// onto the scheduler ([`Self::apply_sfx_ring_ops`]), the scene's runtime
    /// descriptor rows and side-band bank ([`Self::sync_field_sfx`]), the
    /// shared slot-2 / slot-6 region for the current mode (every tick -
    /// [`World::sync_sfx_residency`] is the residency's one writer), the
    /// battle's `monster.snd` banks, then the voice stops before the direct
    /// voice keys, so a release and a re-key of one voice in the same tick
    /// end keyed. The field's CD-XA cues are not drained here: each host
    /// plays them on its own XA lane, first.
    ///
    /// [`World::sync_sfx_residency`]: legaia_engine_core::world::World::sync_sfx_residency
    // REF: FUN_80035B50, FUN_80035BAC, FUN_80035BD0, FUN_800653C8
    pub fn route_world_sfx(
        &mut self,
        world: &mut legaia_engine_core::world::World,
        index: &legaia_engine_scene::scene::ProtIndex,
    ) {
        // A battle's entry and its exit are each a retail mode init
        // (`FUN_8001DCF8`, the battle mode word and the field init's), and
        // the init tears down the held sustained run before the new mode's
        // first cue (`jal 0x80017910` at `0x8001DDA8`).
        let in_battle = world.mode == legaia_engine_mode::mode::SceneMode::Battle;
        if self.sfx_in_battle.is_some_and(|was| was != in_battle) {
            self.release_sustained_sfx();
        }
        if in_battle && self.sfx_in_battle != Some(true) {
            self.sfx_sched.set_battle_ring_cursor(0);
        }
        self.sfx_in_battle = Some(in_battle);
        self.sfx_forced_slot = world.sfx_forced_slot();
        let mut ops = world.take_sfx_ring_ops();
        let drain = world.battle_ring_drain_vsyncs(ring_drain_round_up());
        if in_battle && (ring_at_frame_end() || drain.is_some()) {
            // On Mednafen's battle timing the engine prices where each pass
            // drains (`World::battle_ring_drain_vsyncs`).
            //
            // Off it, a harness seat for the cast channels (`scripts/ci/audio-pcm.py`'s
            // `cast_steps`): retail's frame driver drains the ring at the
            // head of `FUN_80016B6C`, after the frame's work, so a battle cue
            // keys a frame step after the pass that pushed it (the settled
            // "when does a ring cue sound against the frame that pushed it").
            // The port keys it on the pushing tick, one step ahead of its
            // picture's order, which it keeps; the oracle's render holds each
            // batch the step instead. No play path sets it.
            let now = world.clock.display_frames;
            // A batch left for its pass's price: the census closed that pass
            // at the head of this tick, so the drain it names is the pushing
            // pass's own.
            if let Some((at, step, batch)) = self.ring_unpriced.take() {
                let due = at + drain.map_or(step, u64::from).clamp(1, step);
                let i = self.ring_held.partition_point(|(d, _)| *d <= due);
                self.ring_held.insert(i, (due, batch));
            }
            if !ops.is_empty() {
                let step = u64::from(world.battle_frame_step().max(1));
                // A film's step track that carries retail's frame times keys
                // each batch on the vsync the drain ran in
                // (`LEGAIA_DIAG_CAST_RING_AT_FRAME_COST`): `FUN_80016B6C`
                // drains at its head and reads the frame's time after
                // (`jal 0x800173BC` at `0x8001703C`, stored `0x800170B8`),
                // so the key falls inside the frame's work, not at its step.
                let hold = match world.battle.retail_frame_cost {
                    Some(cost) if ring_at_frame_cost() => {
                        let into = if ring_drain_round_up() {
                            u64::from(cost).div_ceil(HBLANKS_PER_VSYNC)
                        } else {
                            u64::from(cost) / HBLANKS_PER_VSYNC
                        };
                        Some(into.clamp(1, step))
                    }
                    _ if ring_at_frame_end() => Some(step),
                    // The pushing pass is priced behind the census of the
                    // frame it drew, at the head of the next tick
                    // (`World::close_pass_after_census`): until then the
                    // world's CPU price is the pass before's, and a cue
                    // pushed by a dear pass behind a cheap one keyed a vsync
                    // early (the steal's first swing after each art commit,
                    // `81` and `192` against retail's `82` and `193`).
                    _ if world.battle.pass_close_deferred => None,
                    _ => Some(drain.map_or(step, u64::from)),
                };
                match hold {
                    Some(hold) => {
                        let due = now + hold;
                        let i = self.ring_held.partition_point(|(d, _)| *d <= due);
                        self.ring_held.insert(i, (due, std::mem::take(&mut ops)));
                    }
                    None => self.ring_unpriced = Some((now, step, std::mem::take(&mut ops))),
                }
            }
            while self.ring_held.first().is_some_and(|(due, _)| *due <= now) {
                ops.extend(self.ring_held.remove(0).1);
            }
        } else if !self.ring_held.is_empty() || self.ring_unpriced.is_some() {
            let mut held: Vec<SfxRingOp> = self.ring_held.drain(..).flat_map(|(_, b)| b).collect();
            held.extend(
                self.ring_unpriced
                    .take()
                    .into_iter()
                    .flat_map(|(_, _, b)| b),
            );
            held.append(&mut ops);
            ops = held;
        }
        // One `World::tick` is one vsync, and the scheduler ticks once per
        // `World::tick`, so the ring ages by the vsyncs one tick spans
        // (`display_frame_step`, always 1) - not by the game-tick cadence
        // `frame_step`, which retail applies once per *game tick* of that
        // many vsyncs. The two schedules are the same in wall time.
        self.apply_sfx_ring_ops(&ops, world.clock.display_frame_step.clamp(1, 255) as u8);
        // Retail's `3` (the field, the overworlds' too) and `0x17`, the card
        // mode a pause menu runs in (`SceneMode::Menu`).
        let field_family = matches!(
            world.mode,
            legaia_engine_mode::mode::SceneMode::Field
                | legaia_engine_mode::mode::SceneMode::WorldMap
                | legaia_engine_mode::mode::SceneMode::Menu
        );
        // A slot-6 side-band bank is not a tail borrower: retail streams it
        // over the field bank in the shared region, and the residency below
        // carries it.
        let side_band = world.tail_side_band_bank().filter(|b| b.slot != 6);
        self.sync_field_sfx(world.runtime_sfx_bundle(), field_family, side_band, |e| {
            index.entry_bytes_extended(e).ok()
        });
        // The slot-2 / slot-6 region follows the mode: the field bank in the
        // field, the class-2 bank in battle, a minigame's own in its mode.
        let shared = world.sync_sfx_residency();
        self.sync_shared_region(shared, |e| index.entry_bytes_extended(e).ok());
        // The battle's two monster.snd banks (VAB slots 7 / 8).
        let monster_banks = world.battle_monster_sound_banks();
        self.sync_battle_monster_banks(&monster_banks, || {
            index
                .entry_bytes(
                    legaia_container_formats::vab_multi_bank::MONSTER_SND_PROT_INDEX as u32,
                )
                .ok()
        });
        self.stop_sfx_voices(&world.take_sfx_voice_stops());
        self.mute_sfx_voices(&world.take_sfx_voice_mutes());
        // While a scene switch's fade runs, the next scene's directly keyed
        // voices and emitters stay queued on the world: they key once the
        // old scene's voices are cut and its banks restaged
        // ([`Self::begin_scene_switch`]).
        // A release is not held: it is the departing scene's emitter freed
        // by the walk's teardown, which keys its voice off on the frame it
        // runs (`map01_tree_revival_cutscene`'s emitter, freed `580` vsyncs
        // in, under the door's fade).
        if self.scene_switch_holding() {
            self.drive_sfx_emitters(&world.take_sfx_emitter_releases());
            self.settle_evicted_voices();
            return;
        }
        // A minigame's directly keyed voices (the slot machine's reel motor).
        for k in world.take_sfx_voice_keys() {
            let keyed = self.key_on_voice_attr(legaia_engine_audio::VoiceAttr::from_cue_words(
                k.voice,
                k.vab_program_tone,
                k.note_and_fine,
                k.volume,
            ));
            log::debug!(
                "direct voice {:#04x} {:?} keyed: {keyed}",
                k.voice,
                k.vab_program_tone
            );
        }
        // The positional emitters' key / volume / release calls.
        self.drive_sfx_emitters(&world.take_sfx_emitter_ops());
        self.settle_evicted_voices();
    }

    /// Drive the positional sound emitters' voices (the part tick's
    /// render-mode-5 arm, `legaia_engine_vm::sfx_emitter`). Each op names a
    /// cue and its first voice; the cue's descriptor - the static table below
    /// `0x200`, the scene's runtime bank at or above it, exactly as the ring
    /// resolves - gives the voice count, program, tone and note, and its
    /// category the bank. A key-on runs the cue key-on per voice
    /// (`FUN_80065034` with the volume pair); a volume op writes the raw
    /// volume to each voice (`FUN_800657D0`); a release keys them off
    /// (`FUN_800250D4`).
    ///
    /// PORT: FUN_80021DF4 (the mode-5 arm's driver calls)
    pub fn drive_sfx_emitters(&mut self, ops: &[legaia_engine_vm::sfx_emitter::EmitterOp]) {
        use legaia_engine_vm::sfx_emitter::EmitterOp;
        let mut keyed: Vec<((i32, i16), std::ops::Range<i32>)> = Vec::new();
        for op in ops {
            let (cue, voice) = match *op {
                EmitterOp::Key { cue, voice, .. }
                | EmitterOp::Volume { cue, voice, .. }
                | EmitterOp::Release { cue, voice } => (cue, voice),
            };
            // (program, tone, note, count) and the bank the category names.
            let resolved = if (0..0x200).contains(&cue) {
                let id = cue as u8;
                self.sfx_bank.get(id).copied().and_then(|e| {
                    Some((
                        (e.program_index, e.tone, e.key, e.voices),
                        self.sfx_vab_for_cue(id)?,
                    ))
                })
            } else {
                legaia_engine_core::world::runtime_sfx_descriptor_in(
                    &self.runtime_sfx_bundle,
                    i16::try_from(cue).unwrap_or(i16::MAX),
                )
                .and_then(|row| {
                    Some((
                        (row[0], row[1], row[2], row[3]),
                        self.sfx_vab_for_category(row[4])?,
                    ))
                })
            };
            let Some(((program, tone, note, count), vab)) = resolved else {
                // The door's switch cleared the scene's descriptors before
                // the walk's teardown freed the emitter: key off the span its
                // key started (`map01_tree_revival_cutscene`'s rumble,
                // freed under the fade).
                if matches!(op, EmitterOp::Release { .. })
                    && let Some(i) = self
                        .emitter_spans
                        .iter()
                        .position(|(k, _)| *k == (cue, voice))
                {
                    let (_, span) = self.emitter_spans.swap_remove(i);
                    let stop: Vec<u8> = span
                        .filter(|v| (0..24).contains(v))
                        .map(|v| v as u8)
                        .collect();
                    self.stop_sfx_voices(&stop);
                }
                continue;
            };
            // The key and release arms walk `row[3] & 0x1F` voices from the
            // first and skip a negative first voice
            // (`legaia_engine_vm::sfx_emitter::emitter_voices`); the volume
            // arm makes no sign test, so a negative first voice still reaches
            // the voices past zero there.
            let span = match *op {
                EmitterOp::Volume { .. } => {
                    i32::from(voice)..i32::from(voice) + i32::from(count & 0x1F)
                }
                _ => legaia_engine_vm::sfx_emitter::emitter_voices(voice, count),
            };
            let first = i32::from(voice);
            let voices = span.filter_map(move |v| {
                (0..24)
                    .contains(&v)
                    .then_some((v as usize, (v - first) as u8))
            });
            match *op {
                EmitterOp::Key { .. } if self.undrawn => {}
                EmitterOp::Key { vol_l, vol_r, .. } => {
                    keyed.push((
                        (cue, voice),
                        legaia_engine_vm::sfx_emitter::emitter_voices(voice, count),
                    ));
                    let voices: Vec<_> = voices.collect();
                    self.audio.with_spu(|spu| {
                        for (v, i) in voices {
                            vab.play_tone_pair(
                                spu,
                                v,
                                usize::from(program),
                                usize::from(tone) + usize::from(i),
                                note,
                                vol_l,
                                vol_r,
                            );
                        }
                    });
                }
                EmitterOp::Volume { left, right, .. } => {
                    let mut mask = 0u32;
                    self.audio.with_spu(|spu| {
                        for (v, _) in voices {
                            spu.voices[v].vol_left = left as i16;
                            spu.voices[v].vol_right = right as i16;
                            mask |= 1 << v;
                        }
                    });
                    // The write rides the score's next flush, ahead of its KON.
                    // REF: FUN_800657D0
                    self.audio.stage_bgm_volume_writes(mask);
                }
                EmitterOp::Release { .. } => {
                    keyed.retain(|(k, _)| *k != (cue, voice));
                    self.emitter_spans.retain(|(k, _)| *k != (cue, voice));
                    let stop: Vec<u8> = voices.map(|(v, _)| v as u8).collect();
                    self.stop_sfx_voices(&stop);
                }
            }
        }
        for (key, span) in keyed {
            match self.emitter_spans.iter_mut().find(|(k, _)| *k == key) {
                Some(e) => e.1 = span,
                None => self.emitter_spans.push((key, span)),
            }
        }
    }

    /// Queue one tick's battle strike / cast cues at their strike-relative
    /// timing, `(actor, target)` riding along. A results-frame
    /// [`LEVEL_UP_CUE`](legaia_engine_battle::victory::LEVEL_UP_CUE) first parks
    /// the reward bank behind the BGM ([`Self::ensure_reward_bank`]), as
    /// retail loads PROT 0889 at results time.
    // REF: FUN_8004E568
    pub fn enqueue_battle_cues(
        &mut self,
        cues: &[legaia_engine_battle::battle_events::BattleSfxCue],
        index: &legaia_engine_scene::scene::ProtIndex,
    ) {
        if cues
            .iter()
            .any(|c| c.kind == legaia_engine_battle::victory::LEVEL_UP_CUE)
            && !self.ensure_reward_bank(|e| index.entry_bytes_extended(e).ok())
        {
            log::info!("level-up jingle bank (PROT 0889) did not stage behind the BGM");
        }
        for cue in cues {
            self.enqueue_sfx(cue.kind, cue.timing_frames, cue.actor_slot, cue.target_slot);
        }
    }

    /// The per-tick tail of the audio frame: rest the duck on the world's
    /// configured level (a loaded save's `_DAT_8008457C`), ramp it one unit,
    /// then advance the scheduler and fire what matured. The duck runs in
    /// every mode - the ramp back to full outlives the battle.
    pub fn tick_audio_frame(&mut self, configured_level: i32) -> SfxFrameReport {
        self.set_duck_reference(configured_level);
        self.tick_duck();
        self.tick_xa_fade();
        self.tick_pack_deferred();
        // A scene switch's hold keeps the cue scheduler still, through the
        // frame it ends on: the next frame's routing restages the new scene's
        // banks before any of its cues fire.
        if self.scene_switch_holding() {
            self.tick_scene_switch();
            return SfxFrameReport::default();
        }
        self.tick_sfx_frame()
    }

    /// Drop every queued SFX cue (scene transition / battle abort).
    pub fn clear_sfx(&mut self) {
        self.sfx_sched.clear();
    }
}

/// Hblanks in one NTSC vsync, the unit of the pacer's frame times.
const HBLANKS_PER_VSYNC: u64 = 263;

/// Whether the harness holds battle ring cues by their frame's measured time
/// rather than its step (`LEGAIA_DIAG_CAST_RING_AT_FRAME_COST`, read once).
fn ring_at_frame_cost() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("LEGAIA_DIAG_CAST_RING_AT_FRAME_COST").is_ok())
}

/// Whether a battle ring cue keys on the first vertical blank after its
/// drain, retail's sound-tick flush (`LEGAIA_DIAG_RING_DRAIN_ROUND_UP`, read
/// once; [`World::battle_ring_drain_vsyncs`]).
///
/// [`World::battle_ring_drain_vsyncs`]: legaia_engine_core::world::World::battle_ring_drain_vsyncs
fn ring_drain_round_up() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("LEGAIA_DIAG_RING_DRAIN_ROUND_UP").is_ok())
}

/// Whether the harness holds battle ring cues to their frame's end
/// (`LEGAIA_DIAG_CAST_RING_AT_FRAME_END`, read once).
fn ring_at_frame_end() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("LEGAIA_DIAG_CAST_RING_AT_FRAME_END").is_ok())
}

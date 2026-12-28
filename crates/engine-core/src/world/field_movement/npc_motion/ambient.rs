//! Ambient NPC and object motion: seeding walkers, the per-frame ambient tick,
//! and the render-scale / tilt / effect outputs.

use super::*;

impl World {
    /// Point every not-yet-started ambient facing channel at its NPC's
    /// current render heading, converted back into the **retail** heading
    /// space the ambient ops work in (`retail = engine - 0x800`).
    ///
    /// Only channels that have not selected a variant yet (`live.is_none()`)
    /// are touched: once a stream is running its `+0x26` is the VM's own, and
    /// rewriting it would teleport a turn mid-ramp.
    pub(crate) fn resync_ambient_start_headings(&mut self) {
        for (slot, chan) in self.npcs.ambient.iter_mut() {
            if chan.live.is_some() {
                continue;
            }
            let engine = (self
                .npcs
                .headings
                .get(slot)
                .copied()
                .unwrap_or(super::super::SPAWN_HEADING)
                & 0x0FFF) as u16;
            chan.vm.heading = engine.wrapping_sub(0x800) & 0x0FFF;
        }
    }

    /// Re-seat every not-yet-started ambient channel on its NPC's current
    /// position. The channel install runs with the carriers, *before* the
    /// spawn-prologue pre-run relocates the story-parked and story-moved
    /// placements - and the `0x18` wander's AABB guard is absolute world
    /// space, so a channel left holding the raw MAN header tile retires its
    /// wander on the first tick and the villager never moves.
    ///
    /// Call after [`Self::pre_run_field_channel_prologues`].
    /// Capture alignment for the retail comparison's `play-window` child
    /// (`LEGAIA_SEAT_WALKERS`): stand the ambient walker whose flat MAN index
    /// (`+0x50`) is `flat` where a retail state holds it - `(x, z)` and the
    /// retail-space heading - on the frame it captures. Where a wanderer
    /// stands and which way it faces is its `rand()` picks and time since the
    /// entry, which no seed replays. The walker's motion channel is moved
    /// with it, so its next step starts from the seat.
    pub fn seed_ambient_walker(&mut self, flat: u16, x: i16, z: i16, heading: u16) {
        let Some(slot) = self.ambient_seat_slot(flat) else {
            // A placed object's stream (`conc3`'s turning Mist ring): its
            // heading is the one the case-5 draw composes. The object stands
            // on its bind seat, so only the heading is taken.
            let record = usize::from(flat);
            if self.npcs.object_ambient.contains_key(&record) {
                self.publish_object_heading(record, heading);
                if let Some(chan) = self.npcs.object_ambient.get_mut(&record) {
                    chan.vm.heading = heading;
                }
            }
            return;
        };
        // A stream-bound placement no talk or menu arm seats publishes its
        // seat only once its stream walks; the state's stands it now.
        if !self.npcs.positions.contains_key(&slot) && !self.npcs.ambient.contains_key(&slot) {
            return;
        }
        self.npcs.positions.insert(slot, (x, z));
        self.npcs.motions.remove(&slot);
        self.npcs
            .headings
            .insert(slot, (heading as i16).wrapping_add(0x800));
        if let Some(chan) = self.npcs.ambient.get_mut(&slot) {
            chan.vm.x = x;
            chan.vm.z = z;
            chan.vm.heading = heading;
        }
    }

    /// The placement slot of the placement whose flat MAN index is `flat`.
    pub fn placement_slot_of_flat(&self, flat: u16) -> Option<u8> {
        self.ambient_seat_slot(flat)
    }

    /// The placement slot of the ambient walker whose flat MAN index is
    /// `flat`: a stream-bound placement whose stream carries a walk op.
    pub fn ambient_walker_slot(&self, flat: u16) -> Option<u8> {
        self.ambient_seat_slot(flat)
            .filter(|slot| self.npcs.ambient.get(slot).is_some_and(|c| c.walks))
    }

    /// Capture alignment for the retail comparison: put the ambient walker
    /// whose flat MAN index is `flat` on the clip a retail state holds for
    /// it (`+0x5C`), when the engine's own stream has it on another.
    ///
    /// A walking stream requests its walk move at the head of a leg and its
    /// stand move at the leg's end (`FUN_80038158` writes `+0x5C`, the
    /// consumer `FUN_800204F8` binds it), so which of the two a wanderer
    /// shows is its `rand()` picks and time since the entry, as its seat
    /// and heading are ([`Self::seed_ambient_walker`]). The clip is bound
    /// as the cue drain binds a re-target ([`Self::drain_field_anim_cues`]):
    /// out of the slot's bank, refused on another skeleton, the cursor at
    /// frame `0` for the clip seat to place. Returns whether the clip
    /// changed.
    // REF: FUN_80038158, FUN_800204F8
    pub fn seed_ambient_walker_clip(
        &mut self,
        flat: u16,
        clip: u8,
        scene_bundle: Option<&legaia_actor_formats::player_anm::PlayerAnmBundle>,
        locomotion_bundle: Option<&legaia_actor_formats::player_anm::PlayerAnmBundle>,
        spawn_party: bool,
    ) -> bool {
        let Some(slot) = self.ambient_walker_slot(flat) else {
            return false;
        };
        self.bind_seated_clip(slot, clip, scene_bundle, locomotion_bundle, spawn_party)
    }

    /// Capture alignment for the retail comparison: put the placement whose
    /// flat MAN index is `flat` on the clip the displayed pass drew it with,
    /// where a capture's sidecar recorded that pass and the clip is not the
    /// one the state's RAM holds. The gate's record bound the newer clip
    /// inside the display lag (`concnow` `P2[13]` turns flat `50` from clip
    /// `21` to `20` one pass before the save), and a replay stood on the
    /// gate holds the newer one too. Bound as
    /// [`Self::seed_ambient_walker_clip`] binds a walker's.
    pub fn seed_displayed_placement_clip(
        &mut self,
        flat: u16,
        clip: u8,
        scene_bundle: Option<&legaia_actor_formats::player_anm::PlayerAnmBundle>,
        locomotion_bundle: Option<&legaia_actor_formats::player_anm::PlayerAnmBundle>,
        spawn_party: bool,
    ) -> bool {
        let Some(slot) = self.ambient_seat_slot(flat) else {
            return false;
        };
        self.bind_seated_clip(slot, clip, scene_bundle, locomotion_bundle, spawn_party)
    }

    /// Bind `clip` on placement `slot` as the cue drain binds a re-target,
    /// when the slot plays another: out of the slot's bank, refused on
    /// another skeleton, the cursor at frame `0` for the clip seat to place.
    fn bind_seated_clip(
        &mut self,
        slot: u8,
        clip: u8,
        scene_bundle: Option<&legaia_actor_formats::player_anm::PlayerAnmBundle>,
        locomotion_bundle: Option<&legaia_actor_formats::player_anm::PlayerAnmBundle>,
        spawn_party: bool,
    ) -> bool {
        if self
            .npcs
            .clip_cursors
            .get(&slot)
            .is_none_or(|c| c.anim_id == clip)
        {
            return false;
        }
        let bundle = if self.npc_clip_party_bank(slot, spawn_party) {
            locomotion_bundle
        } else {
            scene_bundle
        };
        let Some(player) = bundle
            .zip(usize::from(clip).checked_sub(1))
            .and_then(|(b, rec)| {
                legaia_engine_field::field_anim::FieldClipPlayer::from_record(b, rec)
            })
            .filter(|p| self.npc_clip_binds(slot, p))
        else {
            return false;
        };
        self.script_npc_move(slot, clip);
        self.npcs.clip_held.remove(&slot);
        self.npcs.clip_current.insert(slot, clip);
        self.bind_npc_clip_cursor(slot, clip, &player);
        self.npcs.clip_players.insert(slot, player);
        true
    }

    /// Capture alignment for a retail-seeded run: resume the walker `seat`
    /// names where the capture holds its stream - the live variant, op
    /// cursor, cursor word, wander phase and direction and default-move
    /// record. `false` when no ambient channel answers `seat.flat` or its
    /// live variant.
    // REF: FUN_80038158
    pub fn seed_ambient_stream(&mut self, seat: &crate::world::AmbientStreamSeat) -> bool {
        use legaia_scene_formats::man_motion;
        let Some(slot) = self.ambient_seat_slot(seat.flat) else {
            return false;
        };
        let Some(man) = self.field_vm.channels_man.clone() else {
            return false;
        };
        let Ok(man_file) = legaia_scene_formats::man_section::parse(&man) else {
            return false;
        };
        let Ok(bind) = u8::try_from(seat.flat) else {
            return false;
        };
        let records = man_motion::motion_records(&man, &man_file);
        let Some(rec) = man_motion::bound_record(&records, bind) else {
            return false;
        };
        let Some(variant) = man_motion::stream_variants(&man, rec)
            .into_iter()
            .find(|v| v.selector & 0x0FFF == seat.selector & 0x0FFF)
        else {
            // A stream the capture holds unstarted: no variant selected
            // (`+0x86` zero) and the cursor at its head, as one deferred
            // since the scene's entry stands (`doman` flat 21 under its
            // prologue's budgeted turn). The preamble selects its variant on
            // the first tick it runs, from the head; the seed's own run had
            // already started it.
            if seat.selector == 0 && seat.pc == 0 {
                let Some(chan) = self.npcs.ambient.get_mut(&slot) else {
                    return false;
                };
                chan.live = None;
                chan.vm.pc = 0;
                chan.vm.cursor = seat.cursor;
                chan.vm.wander_dir = seat.wander_dir;
                chan.vm.wander_phase = seat.wander_phase;
                chan.vm.default_move = seat.default_move;
                return true;
            }
            return false;
        };
        let Some(chan) = self.npcs.ambient.get_mut(&slot) else {
            return false;
        };
        let Some(live) = chan
            .variants
            .iter()
            .position(|(sel, _)| *sel == variant.selector)
        else {
            return false;
        };
        let Some(code_pc) =
            usize::from(seat.pc).checked_sub(variant.code_offset - rec.stream_offset)
        else {
            return false;
        };
        chan.live = Some(live);
        chan.vm.pc = code_pc as u16;
        chan.vm.cursor = seat.cursor;
        chan.vm.wander_dir = seat.wander_dir;
        chan.vm.wander_phase = seat.wander_phase;
        chan.vm.default_move = seat.default_move;
        true
    }

    /// Capture alignment for a run resumed inside a talk: the touch that
    /// opened it saved the addressed placement's pre-talk heading
    /// (`+0x5A`, retail space) and the talk's end writes it back
    /// ([`Self::release_talk_facing`]). A state saved mid-talk carries the
    /// save in RAM and nothing in the seed takes it, so the end restored
    /// nothing, or the heading the seed's own snap found (the state's
    /// already snapped one), so the RAM's save replaces any the seed made.
    pub fn seed_talk_facing_save(&mut self, flat: u16, heading: u16) {
        let Some(slot) = self.ambient_seat_slot(flat) else {
            return;
        };
        self.npcs.facing_save = Some((slot, (heading as i16).wrapping_add(0x800)));
    }

    /// Capture alignment: the talk a state holds engaged on placement
    /// `flat`, its record parked at `cursor` (retail `+0x9E`) with the
    /// pre-talk heading `saved` (`+0x5A`). The touch that opened it is
    /// history a card load does not replay; staged here, the inline runner
    /// takes the talk up from the cursor on its next field frame, as the
    /// dialog SM runs an engaged record from `+0x9E` every frame.
    /// A shop state's merchant is parked on the op `0x49` that opened the
    /// shop (`retock`'s Arms Shop keeper, cursor `91`): with the shop armed
    /// the runner holds on the op, and once the shop closes it resumes past
    /// it into the merchant's closing line, holding the talk engaged and the
    /// scene's wanderers stood meanwhile. Returns whether the record exists.
    ///
    /// REF: FUN_80039B7C (`0x80039DD8..0x80039E68`)
    pub fn seed_engaged_talk(&mut self, flat: u16, cursor: u16, saved: u16) -> bool {
        let Some(slot) = self.ambient_seat_slot(flat) else {
            return false;
        };
        let Some(mut rec) = self.npcs.dialog_prologue.get(&slot).cloned() else {
            return false;
        };
        if usize::from(cursor) >= rec.body.len() {
            return false;
        }
        rec.entry_pc = usize::from(cursor);
        rec.resume = true;
        self.dialog.active_inline_prologue = Some(rec);
        self.dialog.active_inline_slot = Some(slot);
        self.seed_talk_facing_save(flat, saved);
        true
    }

    /// Capture alignment: the touch mailbox `DAT_80073F1C` a state holds
    /// posted for placement `flat` (its `+0x50`). Retail's one slot keeps a
    /// post until the named actor's stream next reaches a `0x05` wait, whose
    /// touch-wake head consumes it and cuts the wait short
    /// (`0x8003882C..0x8003887C`); the post can predate the state by any
    /// number of passes, and the seed made none.
    /// `town01_npc16_dialogue_first_page` holds `0x34` (flat `52`) from its
    /// first vsync to `421`, where flat `52`'s wander retires into its
    /// `05 78` and walks on a pass later rather than `120` vsyncs later.
    ///
    /// REF: FUN_80038158 (`0x8003882C..0x8003887C`), FUN_8003D038
    pub fn seed_ambient_touch_mailbox(&mut self, flat: u16) {
        let Some(slot) = self.ambient_seat_slot(flat) else {
            return;
        };
        if let Some(chan) = self.npcs.ambient.get_mut(&slot) {
            chan.vm.pending_touch = Some(u32::from(slot));
        }
    }

    /// Capture alignment: tick the ambient channels in the actor-list order
    /// `flats` (flat MAN indices, head to tail) a capture holds, which is
    /// load history no seed replays. A channel `flats` does not name keeps
    /// its slot order after them.
    pub fn seed_ambient_order(&mut self, flats: &[u16]) {
        let slots: Vec<u8> = flats
            .iter()
            .filter_map(|&flat| self.ambient_seat_slot(flat))
            .collect();
        self.npcs.ambient_order = slots;
    }

    /// Capture alignment: the whole placement list `flats` (flat MAN indices,
    /// head to tail) a capture holds, with the placements that carry no
    /// stream. The spawn loop links in ascending order, so what follows the
    /// first step down was linked back at the tail since
    /// ([`FieldNpcState::tail_relinks`]).
    ///
    /// [`FieldNpcState::tail_relinks`]: crate::world::FieldNpcState::tail_relinks
    pub fn seed_actor_list(&mut self, flats: &[u16]) {
        let slots: Vec<u8> = flats
            .iter()
            .filter_map(|&flat| self.ambient_seat_slot(flat))
            .collect();
        let spawned = slots
            .windows(2)
            .position(|w| w[1] < w[0])
            .map_or(slots.len(), |at| at + 1);
        self.npcs.tail_relinks = slots[spawned..].to_vec();
    }

    /// Move ambient channel `slot` to the tail of
    /// [`FieldNpcState::ambient_order`]: a `4C D2` re-seat allocates a fresh
    /// node and links it after the list's last (`FUN_80020454`).
    ///
    /// [`FieldNpcState::ambient_order`]: crate::world::FieldNpcState::ambient_order
    pub(crate) fn relink_ambient_at_tail(&mut self, slot: u8) {
        self.npcs.tail_relinks.retain(|&s| s != slot);
        self.npcs.tail_relinks.push(slot);
        self.npcs.ambient_order.retain(|&s| s != slot);
        if self.npcs.ambient.contains_key(&slot) {
            self.npcs.ambient_order.push(slot);
        }
    }

    /// Start placement `slot`'s parked ambient wait over, as every seat op
    /// does (`AmbientMotion::restart_wait`). `bubu1`'s shopkeepers re-seat
    /// the villagers around the shop with `CC <id> C3`, and retail leaves
    /// each standing there for its whole wait.
    pub(crate) fn restart_ambient_wait(&mut self, slot: u8) {
        if let Some(chan) = self.npcs.ambient.get_mut(&slot) {
            chan.vm.restart_wait();
        }
    }

    /// The `0x23` / `4C 51` NPC arm's list relink: `FUN_801D81E0` unlinks the
    /// actor (`FUN_800204A4`) and links it back at the tail of the placement
    /// list (`FUN_80020454`, the head `_DAT_8007C354`), at `0x801DECD0` and
    /// `0x801E1AA4`. Executed in a scene-entry spawn prologue, the running
    /// placement is itself the list's tail and the slots past it are not
    /// linked yet, so a relink of the running slot changes nothing and any
    /// other lands just before the first unspawned slot.
    ///
    /// PORT: FUN_801D81E0
    pub fn relink_placement_for_seat(&mut self, slot: u8) {
        self.restart_ambient_wait(slot);
        let Some(running) = self.field_vm.prerun_running_slot else {
            self.relink_ambient_at_tail(slot);
            return;
        };
        if slot == running || !self.npcs.ambient.contains_key(&slot) {
            return;
        }
        self.npcs.ambient_order.retain(|&s| s != slot);
        let at = self
            .npcs
            .ambient_order
            .iter()
            .position(|&s| s > running)
            .unwrap_or(self.npcs.ambient_order.len());
        self.npcs.ambient_order.insert(at, slot);
    }

    /// The placement slot an ambient seat's flat MAN index names.
    pub(crate) fn ambient_seat_slot(&self, flat: u16) -> Option<u8> {
        self.channel_view()
            .iter()
            .find(|c| !c.object_bind && c.ctx.script_id == flat)
            .and_then(|c| u8::try_from(c.placement_index).ok())
    }

    /// Where the placement with flat MAN index `flat` stands on the engine's
    /// own run, for the capture child to name what its seats are about to
    /// change: `(x, z)`, the retail-space heading and the clip its cursor
    /// plays, each `None` where the port holds no word of its own.
    #[allow(clippy::type_complexity)]
    pub fn placement_own_seat(
        &self,
        flat: u16,
    ) -> Option<(Option<(i16, i16)>, Option<i16>, Option<u8>)> {
        let slot = self.placement_slot_of_flat(flat)?;
        Some((
            self.npcs.positions.get(&slot).copied(),
            self.npcs
                .headings
                .get(&slot)
                .map(|h| h.wrapping_sub(0x800) & 0x0FFF),
            self.npcs.clip_cursors.get(&slot).map(|c| c.anim_id),
        ))
    }

    /// Capture alignment for the retail comparison
    /// (`LEGAIA_SEAT_PLACEMENTS`): stand the placement whose flat MAN index
    /// is `flat` on `(x, z)`, a tile a finished cutscene beat's `MOVE_TO`
    /// left it on - history a card load does not replay. On a tile the
    /// heading stays the engine's, so the facing channel still scores it; on
    /// the off-map park seat (a beat that parked its cast) the retail-space
    /// `heading` is taken too, the beat's last walk turned it and nothing
    /// draws it there. Returns whether the placement moved.
    pub fn seed_placement_seat(&mut self, flat: u16, x: i16, z: i16, heading: u16) -> bool {
        let Some(slot) = self
            .channel_view()
            .iter()
            .find(|c| !c.object_bind && c.ctx.script_id == flat)
            .and_then(|c| u8::try_from(c.placement_index).ok())
        else {
            return false;
        };
        let hide = legaia_engine_field::man_field_scripts::FIELD_OFFMAP_HIDE_XZ;
        let parked = x >= hide - 64 && z >= hide - 64;
        // A placement the load already parks keeps the load's heading, which
        // is not the beat's: `garmel` `P2[10]` parks Noa and Gala with
        // `CC 1B 51 7F 7F 84 ..` (compass index `4`), and a card load past
        // it hides them facing their spawn's `0`. The heading is still the
        // beat's history, so a parked seat takes it.
        match self.npcs.positions.get(&slot) {
            Some(&p) if p != (x, z) => {}
            Some(_) if parked => {}
            // A placement whose own record seats it nowhere is parked in
            // the port without a position. The beat that parked it in
            // retail left its last walk's heading, and the record's own
            // budgeted turn (`38 <op0> <op1>`) landed long before, so the
            // seat takes the heading and retires the turn the load armed:
            // `urudre1`'s elder (flat `35`) walks out on `C7 23 61 0A 33`
            // facing `1024` and is parked there, where a load past the beat
            // would land its `38 84 05` on `2048`.
            None if parked => {
                self.npcs.rotate_legs.remove(&slot);
                self.npcs.face_legs.remove(&slot);
                if let Some(c) = self
                    .field_vm
                    .channels
                    .iter_mut()
                    .find(|c| !c.object_bind && c.ctx.script_id == flat)
                {
                    c.ctx.flags &= !0x400;
                }
                self.npcs
                    .headings
                    .insert(slot, (heading as i16).wrapping_add(0x800));
                if let Some(chan) = self.npcs.ambient.get_mut(&slot) {
                    chan.vm.heading = heading;
                }
                return true;
            }
            // The same placement stood on a tile by a beat: `urudre1`
            // `P2[0]` brings flat `34` in with `A3 22 25 16`.
            None => {}
            _ => return false,
        }
        self.npcs.positions.insert(slot, (x, z));
        self.npcs.motions.remove(&slot);
        // A body at a script-held height stands at it wherever it is drawn:
        // the height arm writes it only for a body inside the cull box, and
        // the seat may bring one in from outside on the frame it is drawn
        // (`map03`'s Floating Castle, `-900` over the plain).
        let (flags, field_8e) = self.field_channel_flags_and_8e(slot);
        if flags & 0x2000_0000 != 0 {
            self.npcs.glide_y.insert(slot, field_8e.wrapping_neg());
        }
        if parked {
            self.npcs
                .headings
                .insert(slot, (heading as i16).wrapping_add(0x800));
        }
        if let Some(chan) = self.npcs.ambient.get_mut(&slot) {
            chan.vm.x = x;
            chan.vm.z = z;
            if parked {
                chan.vm.heading = heading;
            }
        }
        true
    }

    /// Capture alignment for the retail comparison (`LEGAIA_SEAT_HEADINGS`):
    /// turn the placement whose flat MAN index is `flat` to the retail-space
    /// `heading` a finished beat turned it to, where the engine already
    /// stands it on retail's `(x, z)`: a card load past the beat stands it on
    /// its record's seat with the record's facing. A placement the engine
    /// stands elsewhere keeps its own heading, so the position channel and
    /// the facing channel both still score it. Returns whether it turned.
    pub fn seed_placement_heading(&mut self, flat: u16, x: i16, z: i16, heading: u16) -> bool {
        let Some(slot) = self.ambient_seat_slot(flat) else {
            return false;
        };
        if self.npcs.positions.get(&slot) != Some(&(x, z)) {
            return false;
        }
        let engine = (heading as i16).wrapping_add(0x800) & 0x0FFF;
        if self.npcs.headings.get(&slot).map(|h| h & 0x0FFF) == Some(engine) {
            return false;
        }
        self.npcs.headings.insert(slot, engine);
        if let Some(chan) = self.npcs.ambient.get_mut(&slot) {
            chan.vm.heading = heading;
        }
        true
    }

    /// Capture alignment for the retail comparison (`LEGAIA_SEAT_LOOKS`):
    /// the look turn of the placement whose flat MAN index is `flat` as the
    /// displayed frame drew it. Returns whether the placement was found.
    pub fn seed_placement_look(&mut self, flat: u16, object: u8, angles: [i16; 3]) -> bool {
        let Some(slot) = self.ambient_seat_slot(flat) else {
            return false;
        };
        let key = legaia_engine_field::actor_look::LookKey::Npc(slot);
        self.npcs.looks.write(key, object, angles);
        true
    }

    /// Capture alignment for the retail comparison (`LEGAIA_SEAT_TILTS`):
    /// stand the placement whose flat MAN index is `flat` on retail's X / Z
    /// Euler angles (`+0x24` / `+0x28`) as the displayed frame drew them.
    /// The two words are tweened by the placement's own motion stream (ops
    /// `0x15` / `0x16`) and by the field VM (`4C 43` / `4C 44`), on clocks
    /// that run through the scene's text boxes, which the replay pages at
    /// its own pace: `juui1`'s flying party sways on loops the gate does not
    /// meet in phase. Both writers' copies are overwritten, so the draw
    /// (`World::field_npc_tilt`) reads the seat whichever wrote last.
    /// Returns whether the placement was found.
    pub fn seed_placement_tilt(&mut self, flat: u16, pitch: i16, roll: i16) -> bool {
        let Some(slot) = self.ambient_seat_slot(flat) else {
            return false;
        };
        if (pitch, roll) != (0, 0) {
            self.npcs.tilts.insert(slot, (pitch, roll));
        } else {
            self.npcs.tilts.remove(&slot);
        }
        if let Some(chan) = self.npcs.ambient.get_mut(&slot) {
            chan.vm.pitch = pitch;
            chan.vm.roll = roll;
        }
        for c in self
            .field_vm
            .channels
            .iter_mut()
            .filter(|c| !c.object_bind && c.placement_index == usize::from(slot))
        {
            c.ctx.field_24 = pitch;
            c.ctx.field_28 = roll;
        }
        true
    }

    /// Capture alignment for the retail comparison's `play-window` child
    /// (`LEGAIA_SEAT_OBJECT_HEADINGS`): the heading `+0x26` of the placed
    /// object whose flat MAN index is `flat`, as a retail state's displayed
    /// frame drew it. Returns the heading the engine held, `None` for an
    /// actor that is no bound object.
    pub fn seed_object_heading(&mut self, flat: u16, heading: u16) -> Option<u16> {
        let c = self
            .field_vm
            .channels
            .iter_mut()
            .find(|c| c.object_bind && c.ctx.script_id == flat)?;
        Some(std::mem::replace(&mut c.ctx.field_26, heading) & 0x0FFF)
    }

    /// Capture alignment for the retail comparison's `play-window` child
    /// (`LEGAIA_SEAT_OBJECT_SCALES`): the render scale `+0x72` of the field
    /// actor whose flat MAN index is `flat`, a placed object's or a
    /// placement's, as a retail state's displayed frame drew it. Returns the
    /// scale the engine held, `None` for an actor it has no channel for.
    pub fn seed_actor_scale(&mut self, flat: u16, scale: u16) -> Option<u16> {
        let c = self
            .field_vm
            .channels
            .iter_mut()
            .find(|c| c.ctx.script_id == flat)?;
        Some(std::mem::replace(&mut c.ctx.field_72, scale))
    }

    /// Capture alignment for the retail comparison's `play-window` child
    /// (`LEGAIA_SEAT_TINTS`): the draw tint of the placement whose flat MAN
    /// index is `flat` (`+0x74` far colour, `+0x78` its `IR0`) as a retail
    /// state's displayed frame drew it. A `4C 81` fade's phase is the time
    /// since the op, which the replay re-times, and a finished one is history
    /// where the record that ran it has ended. A placed object takes the pair
    /// on its own channel, and flat `0xF8` is the player. The tween is dropped: the frame is the capture's.
    /// Returns whether the seat changed what the actor draws with.
    pub fn seed_actor_tint(&mut self, flat: u16, colour: u32, blend: u16) -> bool {
        if let Some(c) = self
            .field_vm
            .channels
            .iter_mut()
            .find(|c| c.object_bind && c.ctx.script_id == flat)
        {
            if c.ctx.field_78 == blend && (blend == 0 || c.ctx.field_74 == colour) {
                return false;
            }
            c.ctx.field_74 = colour;
            c.ctx.field_78 = blend;
            return true;
        }
        use legaia_engine_field::object_tint::ActorTintKey;
        let key = if flat == 0xF8 {
            ActorTintKey::Player
        } else if let Some(slot) = self.ambient_seat_slot(flat) {
            ActorTintKey::Npc(usize::from(slot))
        } else {
            return false;
        };
        let held = self.field_vm.actor_tints.get(&key);
        if blend == held.map_or(0, |t| t.blend)
            && (blend == 0 || held.is_some_and(|t| t.colour == colour & 0x00FF_FFFF))
        {
            return false;
        }
        self.field_vm.actor_tints.insert(
            key,
            legaia_engine_field::object_tint::ActorTint {
                colour: colour & 0x00FF_FFFF,
                blend,
                ..Default::default()
            },
        );
        true
    }

    pub(crate) fn resync_ambient_start_positions(&mut self) {
        for (slot, chan) in self.npcs.ambient.iter_mut() {
            if chan.live.is_some() {
                continue;
            }
            if let Some(&(x, z)) = self.npcs.positions.get(slot) {
                chan.vm.x = x;
                chan.vm.z = z;
                // The anchor tile `+0x8C` / `+0x8D` re-seats with the
                // position: op `0x06` measures its box relative to it, so a
                // channel left holding the raw MAN header tile would bound a
                // relocated villager against where it used to stand.
                chan.vm.home_tile = (((x >> 7) & 0x7F) as u8, ((z >> 7) & 0x7F) as u8);
            }
        }
    }

    /// Seed the per-NPC **ambient facing** channels from the scene MAN's
    /// tail-section-1 motion streams - the idle turn-in-place behaviour of the
    /// second motion VM (`FUN_80038158` ops `0x04` / `0x0D`, ported at
    /// [`legaia_engine_motion_vm::ambient_motion`]). Without this a standing town NPC
    /// holds one heading forever where retail NPCs slowly look around.
    ///
    /// Binding resolution is the installer's: `FUN_8003A9D4` matches each
    /// record's `actor_id` byte against actor `+0x50`, and the placement
    /// spawner `FUN_8003A1E4` writes `+0x50 = N0 + placement_index` (`N0` =
    /// the MAN's partition-0 record count). The full variant table is carried
    /// per slot, not just the fresh-game one, because retail re-selects the
    /// live variant every tick against `DAT_80085758`
    /// ([`FieldNpcAmbient::select_variant`]).
    ///
    /// Each channel's VM starts from the heading the NPC is already standing
    /// in ([`crate::world::FieldNpcState::headings`], seeded by
    /// [`Self::seed_field_npc_facings`]), converted back into the **retail**
    /// heading space the ambient ops work in (`retail = engine - 0x800`), so
    /// an ambient turn starts where the spawn prologue left the actor.
    ///
    /// Call after [`Self::seed_field_npc_facings`].
    // PORT: FUN_80038158 (stream binding + variant table)
    // REF: FUN_8003A9D4 (binding installer), FUN_8003A1E4 (+0x50 = N0 + index)
    pub fn seed_field_npc_ambient(
        &mut self,
        man_file: &legaia_scene_formats::man_section::ManFile,
        man: &[u8],
    ) {
        use legaia_scene_formats::man_motion;
        self.npcs.ambient.clear();
        // The `+0x24` / `+0x28` angles the ambient tick publishes belong to
        // the actor that tweened them, and the load re-spawns every actor.
        // A slot the new scene binds no stream to never republishes, so a
        // `juui1` tilt (op `0x16`) drew on whatever NPC the next scene seats
        // in that slot.
        // REF: FUN_8001ADA4
        self.npcs.tilts.clear();
        let Some(n0) = man_file.partitions.first().map(|p| p.len()) else {
            return;
        };
        let records = man_motion::motion_records(man, man_file);
        // Streams bound to placed objects: an `actor_id` below `N0` names a
        // partition-0 record, the bind record a `.MAP` object's actor
        // carries in `+0x50`.
        self.npcs.object_ambient.clear();
        self.npcs.object_models.clear();
        self.npcs.object_headings.clear();
        for rec in &records {
            for b in &rec.bindings {
                let record = usize::from(b.actor_id);
                // The installer stores every binding's stream, so the last
                // record naming the object is the one it runs.
                if record >= n0
                    || !man_motion::bound_record(&records, b.actor_id)
                        .is_some_and(|r| r.index == rec.index)
                {
                    continue;
                }
                let variants: Vec<(u16, Vec<u8>)> = man_motion::stream_variants(man, rec)
                    .into_iter()
                    .filter_map(|v| {
                        man.get(v.code_offset..v.code_end)
                            .map(|code| (v.selector, code.to_vec()))
                    })
                    .filter(|(_, code)| !code.is_empty())
                    .collect();
                if variants.is_empty() {
                    continue;
                }
                let vm = legaia_engine_motion_vm::ambient_motion::AmbientMotion::new(
                    u32::from(b.actor_id),
                    0,
                );
                self.npcs.object_ambient.insert(
                    record,
                    FieldNpcAmbient {
                        variants,
                        live: None,
                        vm,
                        walks: false,
                        defers: b.enable & 1 != 0,
                    },
                );
            }
        }
        for p in man_file.actor_placements(man) {
            let Ok(slot) = u8::try_from(p.index) else {
                continue;
            };
            let Some(bind_id) = n0.checked_add(p.index).and_then(|v| u8::try_from(v).ok()) else {
                continue;
            };
            if bind_id >= man_motion::ACTOR_PLAYER {
                continue; // collides with the 0xF8/0xFB special ids
            }
            // The last record that binds the id: the installer stores every
            // binding's stream, so a later record replaces an earlier one.
            // REF: FUN_8003A9D4
            let Some(rec) = man_motion::bound_record(&records, bind_id) else {
                continue;
            };
            let variants: Vec<(u16, Vec<u8>)> = man_motion::stream_variants(man, rec)
                .into_iter()
                .filter_map(|v| {
                    man.get(v.code_offset..v.code_end)
                        .map(|code| (v.selector, code.to_vec()))
                })
                .filter(|(_, code)| !code.is_empty())
                .collect();
            if variants.is_empty() {
                continue;
            }
            // The ambient ops live in retail heading space; the engine's
            // render heading is the same compass rotated a half turn.
            let engine_heading = (self.npcs.heading(slot) & 0x0FFF) as u16;
            let retail_heading = engine_heading.wrapping_sub(0x800) & 0x0FFF;
            // Seat the channel where the spawn prologue left the actor: the
            // wander op's AABB guard is absolute, so a channel started at
            // the origin would retire its wander on the first tick. A
            // placement no arm above published a seat for stands where the
            // spawner put it, its header tile's centre (`FUN_8003A1E4`
            // `0x8003A328..0x8003A354`): started at the origin, `koin1`'s
            // flat `57` walked its stream from `(0, 0)` and published `(4, 0)`
            // where retail's floats at `(9408, 8512)`.
            let (px, pz) = self
                .npcs
                .positions
                .get(&slot)
                .copied()
                .unwrap_or((p.world_x, p.world_z));
            let mut vm = legaia_engine_motion_vm::ambient_motion::AmbientMotion::new(
                u32::from(slot),
                retail_heading,
            )
            .with_position(px, pz);
            // The seater's class bit: `FUN_8003A1E4` ORs `0x20000` into every
            // partition-1 placement it seats (`0x8003A3A4..0x8003A3B4`), so
            // the channel's `+0x10` word starts with it - the gate the
            // motion-pause kick (`Self::kick_field_npc_motion_pause`) tests.
            vm.actor_flags |= legaia_engine_field::motion_pause::MOVING_CLASS;
            let walks = variants.iter().any(|(_, code)| stream_has_walk_op(code));
            let defers = rec
                .bindings
                .iter()
                .find(|b| b.actor_id == bind_id)
                .is_some_and(|b| b.enable & 1 != 0);
            self.npcs.ambient.insert(
                slot,
                FieldNpcAmbient {
                    variants,
                    live: None,
                    vm,
                    walks,
                    defers,
                },
            );
        }
        // Spawn order: `FUN_8003AEB0` seats the placements in partition
        // order and each new node links at the list's tail.
        self.npcs.ambient_order = self.npcs.ambient.keys().copied().collect();
    }

    /// Where placement `slot` sits in the actor list `FUN_8002519C` walks:
    /// after every placement still in spawn (slot) order when a seat op or a
    /// re-seat moved it to the tail ([`FieldNpcState::tail_relinks`]), in
    /// slot order otherwise. Sorting by it puts legs on different actors in
    /// the order their walk kernels run in one frame.
    ///
    /// [`FieldNpcState::tail_relinks`]: crate::world::FieldNpcState::tail_relinks
    /// REF: FUN_8002519C, FUN_80020454, FUN_801D81E0
    pub(crate) fn actor_list_key(&self, slot: u8) -> (bool, usize) {
        match self.npcs.tail_relinks.iter().position(|&s| s == slot) {
            Some(i) => (true, i),
            None => (false, usize::from(slot)),
        }
    }

    /// The ambient channels in tick order: [`FieldNpcState::ambient_order`],
    /// then any channel a test inserted without one, in slot order.
    ///
    /// [`FieldNpcState::ambient_order`]: crate::world::FieldNpcState::ambient_order
    fn ambient_tick_order(&self) -> Vec<u8> {
        let mut seen = [false; 256];
        let mut order = Vec::with_capacity(self.npcs.ambient.len());
        for slot in self
            .npcs
            .ambient_order
            .iter()
            .copied()
            .chain(self.npcs.ambient.keys().copied())
        {
            if self.npcs.ambient.contains_key(&slot) && !seen[usize::from(slot)] {
                seen[usize::from(slot)] = true;
                order.push(slot);
            }
        }
        order
    }

    /// Step every NPC's ambient facing channel one **actor game tick** and
    /// mirror the result into [`crate::world::FieldNpcState::headings`].
    ///
    /// `speed` is retail's `DAT_1F800393` ([`legaia_engine_vm::frame_clock::FrameClock::frame_step`]). The two ops
    /// respond to it differently and both readings are the retail law:
    /// `0x04`'s cursor is `addiu a0, a0, 1` - unit-per-tick, scalar-invariant,
    /// so its budget is denominated in *ticks*; `0x0D`'s wait cursor advances
    /// by the scalar, which is precisely what keeps it in lockstep with the
    /// ramp scheduler (`FUN_80036D80` decrements `remaining` by the same
    /// scalar, so op and ramp retire together).
    ///
    /// **The mirror is gated on the VM having actually moved the heading**,
    /// the same contract [`legaia_engine_motion_vm::motion_vm::MotionState`]'s
    /// `yaw_written` buys for the walk channel: an NPC parked in a `0x05`
    /// wait op must not re-stamp its stale ambient heading over a pose some
    /// other writer set - the interact "face the speaker" bearing, a scripted
    /// channel facing. Only a tick that changed the raw `+0x26` writes back.
    ///
    /// Retail's variant preamble re-selects the live variant every tick
    /// against `DAT_80085758`; a swap reseeds the record's cursor, so the
    /// port resets the VM's PC / cursor on a change rather than resuming the
    /// old variant's offset into new bytecode.
    // This is the host driver, not the port: both routines are ported in
    // `legaia_engine_motion_vm::ambient_motion`, whose module-level `PORT:` line
    // claims them, and this method only steps that VM and publishes the
    // result. So the tags here are cross-references - the same form
    // `world/frame_tick.rs`'s call site already uses for the pair.
    // REF: FUN_80038158 (facing channel drive), FUN_80036D80 (ramp pool)
    /// The channels that still read the engaged bit set on the pass it clears.
    ///
    /// The runner `FUN_80039B7C` clears the player's `+0x10 & 0x80000` while
    /// `FUN_8002519C` walks the actor list, at the node of the context whose
    /// raw `0x21` ended the engagement (`0x80039EF8`), and each stream's
    /// deferral gate reads the bit on its own tick (`0x8003819C..0x800381B4`):
    /// a node ahead of the owner has already been skipped this pass and starts
    /// again on the next, one behind it starts on this one. The owner's own
    /// stream runs after its runner in the same node (`FUN_8003BC08`: runner
    /// `0x8003BD34`, stream `0x8003BD98`), and the `21` that clears the bit
    /// also drops the owner's `+0x10 & 0x100` (`0x80039E68..0x80039E7C`), so
    /// the owner starts on the clearing pass too: `town01`'s placement `52`
    /// turns off its restored heading on the pass its talk's record ends.
    ///
    /// The ambient tick runs after the frame's talk teardown, so it reads the
    /// clearing on the pass it happens. The bit is one word raised and read
    /// per pass, so the port reads it once and holds the channels ahead of
    /// the owner here for the one pass. A
    /// placement's record that engages the player with no box up (a boss
    /// stager's touch record) owns the release the same way:
    /// `rim_elm_queen_bee_battle`'s flat `57` ends its record at vsync `84`,
    /// flat `73` behind it turns on that pass and flats `43` / `45` ahead of
    /// it on the next. An
    /// engagement with no node on the list (a helper record linked at the
    /// tail, the scene hold) clears between passes: nothing is held. A seat
    /// reading a state's list, or the spawn loop, gives the same ascending
    /// prefix, so the boundary an object owner needs comes off the order.
    ///
    /// REF: FUN_80039B7C, FUN_8002519C, FUN_80038158
    pub(crate) fn ambient_engage_release_held(
        &mut self,
        engaged: bool,
    ) -> std::collections::BTreeSet<u8> {
        use crate::world::AmbientEngageOwner as Owner;
        let was = std::mem::replace(&mut self.npcs.ambient_engaged, engaged);
        if engaged {
            // A placement whose own record holds the player without a box
            // up is an owner too: its node runs the record
            // (`+0x10 & 0x100`) as a talker's does, whether the engine
            // carries it as the interaction timeline (a boss stager) or
            // only as the touch's outstanding heading save.
            let owner = self
                .dialog
                .inline
                .as_ref()
                .and_then(|id| {
                    id.prop_anchor
                        .map(|_| Owner::Object)
                        .or(id.npc_slot.map(Owner::Placement))
                })
                .or_else(|| {
                    self.cutscene
                        .timeline
                        .as_ref()
                        .filter(|tl| !tl.done)
                        .and_then(|tl| tl.interaction_slot)
                        .or(self.npcs.facing_save.map(|(slot, _)| slot))
                        .map(Owner::Placement)
                });
            if owner.is_some() {
                self.npcs.ambient_engage_owner = owner;
            }
            return Default::default();
        }
        let owner = self.npcs.ambient_engage_owner.take();
        if !was {
            return Default::default();
        }
        self.ambient_channels_ahead_of(owner)
    }

    /// The channels the walk reaches ahead of `owner`'s node this pass.
    fn ambient_channels_ahead_of(
        &self,
        owner: Option<crate::world::AmbientEngageOwner>,
    ) -> std::collections::BTreeSet<u8> {
        use crate::world::AmbientEngageOwner as Owner;
        let order = &self.npcs.ambient_order;
        // A streamless owner a seat op linked back at the tail stands behind
        // everything linked before it: `conc3`'s flat `68`, which `P2[10]`
        // seats with `A3 44 1D 24`, holds all four walkers for the pass its
        // talk ends on.
        if let Some(Owner::Placement(slot)) = owner
            && !order.contains(&slot)
            && self.npcs.tail_relinks.contains(&slot)
        {
            let at = self.actor_list_key(slot);
            return order
                .iter()
                .copied()
                .filter(|&s| self.actor_list_key(s) < at)
                .collect();
        }
        // The channels still in spawn order: up to the first one linked back
        // at the tail. The streams' own order shows that link only where it
        // steps down: `town0b`'s relinked walkers ascend, and its door
        // (flat `1`) ends its record ahead of flat `84`, which steps on that
        // pass.
        let spawn_ordered = || {
            let relinked = order
                .iter()
                .position(|s| self.npcs.tail_relinks.contains(s))
                .unwrap_or(order.len());
            order
                .windows(2)
                .position(|w| w[1] < w[0])
                .map_or(relinked, |at| relinked.min(at + 1))
        };
        let ahead = match owner {
            // An owner with no stream of its own has no entry here: it sits
            // where the spawn loop put it, among the channels still in spawn
            // order, behind the ones with a lower slot.
            Some(Owner::Placement(slot)) => {
                order.iter().position(|&s| s == slot).unwrap_or_else(|| {
                    order[..spawn_ordered()]
                        .iter()
                        .take_while(|&&s| s < slot)
                        .count()
                })
            }
            Some(Owner::Object) => spawn_ordered(),
            None => 0,
        };
        order[..ahead].iter().copied().collect()
    }

    /// The channels the walk reaches behind placement `a` and ahead of `b`.
    pub(crate) fn ambient_channels_between(&self, a: u8, b: u8) -> std::collections::BTreeSet<u8> {
        let (a, b) = (self.actor_list_key(a), self.actor_list_key(b));
        self.npcs
            .ambient
            .keys()
            .copied()
            .filter(|&s| (a..b).contains(&self.actor_list_key(s)) && a != self.actor_list_key(s))
            .collect()
    }

    /// The channels that still read the engaged bit clear on the pass a
    /// touched object's record hands the talk to a placement.
    ///
    /// A touch that lands on an object whose record forwards the talk to a
    /// placement (the `retock` inn counter to its keeper) stands every
    /// stream on the touch pass, and the player's `+0x10 & 0x80000` is down
    /// again when that pass ends. The placement's record takes its first
    /// slice on the next pass at its own node of the walk `FUN_8002519C`
    /// makes over the placements' list, and raises the bit there
    /// (`0x80039DB8..0x80039DD4`): the streams ahead of it read the bit still
    /// down and run, those behind it are deferred (`0x8003819C..0x800381B4`).
    /// The port carries the object's engagement across both passes, so this
    /// frees the channels ahead of the new owner for the handing pass.
    /// Capture-pinned by the `inn_stay` film (`retock_inn_stay_prompt`,
    /// Cross every `40` vsyncs, `autorun_field_rand_callers.lua` with
    /// `LEGAIA_CTX_LOG=1`): the keeper (flat `51`) takes the touch
    /// (`+0x10 & 0x100`) on vsync `503` with the player's bit down at the
    /// pass end, starts its record and raises the bit on `505`; the
    /// wanderers ahead of it (flats `40..50`) stand on `503`, step on `505`
    /// and stand from `507`. Without it they stood a pass early and every
    /// later walk-leg draw (`0x80039080`) came a pass late.
    ///
    /// REF: FUN_80039B7C, FUN_8002519C, FUN_80038158
    fn ambient_engage_handed_free(
        &self,
        before: Option<crate::world::AmbientEngageOwner>,
        engaged: bool,
    ) -> std::collections::BTreeSet<u8> {
        use crate::world::AmbientEngageOwner as Owner;
        match (before, self.npcs.ambient_engage_owner) {
            (Some(Owner::Object), Some(owner @ Owner::Placement(_))) if engaged => {
                self.ambient_channels_ahead_of(Some(owner))
            }
            _ => Default::default(),
        }
    }

    /// Whether the scene host's walk-on dispatch, behind this tick, spawns a
    /// record on the player's crossing this frame.
    ///
    /// Retail's tile compare runs in the player's node (`FUN_801D1EC4` from
    /// the settle), the new record's context node sits in list
    /// `_DAT_8007C34C` and the placements in `_DAT_8007C354`, so the walk
    /// (`FUN_8002519C`) runs the record's first slice before any placement's
    /// driver `FUN_8003BC08`. A slice that raises the system lock
    /// (`_DAT_1F800394 & 0x400`) or engages the player stands every stream on
    /// that frame. The port's compare runs behind the world tick, so on a
    /// spawning crossing the streams wait for it
    /// ([`Self::run_owed_field_npc_ambient`]). `rayman` `P2[14]`'s cutscene
    /// film holds three villagers mid-turn on the spawn frame; ticked ahead
    /// of the slice each took one more `0x80` step than retail's.
    ///
    /// A scene's arrival is a crossing too: `town01`'s opening record sits on
    /// the arrival tile, and retail's villagers hold the clip their prologue
    /// seated from the first pass, where a free first pass put three of them
    /// into their stream's standing clip.
    ///
    /// The test is the dispatch's own, short of the record's install gate: a
    /// changed tile on a game frame, under no script, admitted by its cell
    /// and the player's movement lock, whose first kind-1 record has a
    /// non-zero gate. Only a scene host seats the tiles.
    // REF: FUN_801D1EC4, FUN_8002519C, FUN_8003BC08
    pub(crate) fn walk_on_spawn_due(&self) -> bool {
        if self.npcs.walk_on_spawn_tiles.is_empty() || !self.clock.game_tick_fired {
            return false;
        }
        let Some(actor) = self
            .player_actor_slot
            .and_then(|s| self.actors.get(usize::from(s)))
        else {
            return false;
        };
        let (tx, tz) = (
            i32::from(actor.move_state.world_x) >> 7,
            i32::from(actor.move_state.world_z) >> 7,
        );
        if !(0..=0x7F).contains(&tx) || !(0..=0x7F).contains(&tz) {
            return false;
        }
        let tile = (tx as u8, tz as u8);
        if self.npcs.walk_on_last_tile == Some(tile)
            || !self.npcs.walk_on_spawn_tiles.contains(&tile)
        {
            return false;
        }
        let cell = self
            .terrain
            .object_cells
            .get(usize::from(tile.1) * 0x80 + usize::from(tile.0))
            .copied()
            .unwrap_or(legaia_engine_field::field_warp_tile::WALK_ON_CELL_MASK);
        let locked =
            actor.move_state.flags & legaia_engine_field::field_warp_tile::MOVEMENT_LOCK != 0;
        legaia_engine_field::field_warp_tile::cell_admits_walk_on(cell)
            && !locked
            && !self.name_entry_active()
            && self.board.grid.is_none()
            && self.active_fmv().is_none()
            && !self.field_scripts_held_for_battle()
            && !self.cutscene_timeline_active()
            && !self.dialogue_owns_input()
            && !self.script_context_engages_player()
    }

    /// Whether the scene host runs the first slice of a record this pass
    /// spawned (op `0x44`) behind this tick.
    ///
    /// Its node joins list `_DAT_8007C34C`, so the walk runs the slice ahead
    /// of every placement's stream, as a walk-on's
    /// ([`Self::walk_on_spawn_due`]): `map03` `P2[18]` seats the station
    /// carts and sets the flag their streams pick a variant by, and retail's
    /// carts pull out on that pass. A spawner that stands last on the list
    /// leaves its record for the next walk.
    // REF: FUN_8003BDE0, FUN_8002519C, FUN_80038158
    pub(crate) fn record_spawn_due(&self) -> bool {
        let vm = &self.field_vm;
        self.clock.game_tick_fired
            && vm
                .pending_record_spawns
                .iter()
                .any(|r| !vm.late_record_spawns.contains(r))
    }

    /// The part walk [`Self::walk_on_spawn_due`] held and the streams it or
    /// [`Self::record_spawn_due`] held for the host's record: the scene host
    /// runs them behind it, and a tick no host followed runs them at the head
    /// of the next.
    ///
    /// The new record's context is on list `0` and the parts on list `1`, so
    /// a part its first slice seats takes its walk tick on the crossing's own
    /// pass. `nilboa` stager record `13` plays cue `0x20D` and waits a random
    /// time ahead of `0x20E`: retail runs that wait in `51` passes from the
    /// crossing, one of them the crossing's.
    pub fn run_owed_field_npc_ambient(&mut self) {
        if std::mem::take(&mut self.npcs.ambient_owed) {
            self.bank_part_walk_for_new_parts(true);
            self.run_banked_ambient_part_ticks();
            self.tick_field_npc_ambient();
            self.tick_field_npc_heights();
        }
    }

    pub fn tick_field_npc_ambient(&mut self) {
        self.tick_field_npc_streams();
        self.aim_face_legs_after_streams();
    }

    fn tick_field_npc_streams(&mut self) {
        use crate::world::AmbientEngageOwner as Owner;
        self.tick_object_ambient();
        if self.npcs.ambient.is_empty() {
            return;
        }
        let speed = self.clock.frame_step.max(1);
        // The walk half's collision service. Retail's two probes
        // (`FUN_801cf8ac` direct for the directional steps, `FUN_801d5a68`'s
        // three-point fan for the wander) both box-test against the
        // **player actor only** - not the wall grid, not other NPCs - so an
        // ambient walker's containment is its op's authored AABB and the
        // sole thing that can stop a step is the player standing in it.
        //
        // The opt-in liveliness (`Self::animate_field_npcs`) gates the
        // *mirror*, not the interpreter: with it off the stream still runs
        // its walk ops at their authored cadence, but neither the position
        // nor the walk-implied facing is published, so nothing on screen
        // moves. Suppressing the ops instead would stall the stream on its
        // first walking op (a blocked step re-runs forever without advancing
        // the PC) and a `0x07`/`0x08` story-flag write further down it would
        // then never fire.
        //
        // The VM's own position therefore drifts from the published seat
        // while the flag is off. That only shows if the flag is flipped
        // mid-scene, which no real entry path does - it is set once at boot
        // (`play-window`, opt-out `--no-live-npcs`).
        let live_walk = self.npcs.animate;
        let player = if live_walk {
            self.player_field_position()
        } else {
            None
        };
        let slots = self.ambient_tick_order();
        let mut globals_in = self.flags.story_flags;
        // Retail's engaged bit `+0x10 & 0x80000`. The engine raises the word
        // itself only on a touch post and reads a script context's
        // engagement through its predicate. A talk or a touched object's
        // run engages the player too: the record runner raises the bit on
        // the record's first slice (`0x80039DB8..0x80039DD4`) and drops it
        // when the last engaged record ends on its `21` and the count at
        // `*(_DAT_801C6EA4) + 0xA` reaches zero (`0x80039EE8..0x80039F14`),
        // so every deferring stream stands for the whole conversation, not
        // only the talker (`town01_npc16_dialogue_first_page`: retail's
        // wanderers hold their seats for a 300-vsync film under an open box).
        // A record spawned this pass (op `0x44`) has raised the count for
        // itself inside the spawner's slice (`0x8003C0C0..0x8003C0CC`), so
        // the spawner's own `0x21` leaves the bit up and no stream is
        // released between the two; the host installs it behind this tick.
        // REF: FUN_8003BDE0
        let player_engaged = self.script_context_engages_player()
            || self.dialog.inline.is_some()
            || !self.field_vm.pending_record_spawns.is_empty()
            || self
                .player_actor_slot
                .and_then(|s| self.actors.get(usize::from(s)))
                .is_some_and(|a| {
                    a.move_state.flags & legaia_engine_field::field_actor_program::PLAYER_ENGAGED
                        != 0
                });
        let talker = self.dialog.inline.as_ref().and_then(|id| id.npc_slot);
        let owner_before = self
            .npcs
            .ambient_engaged
            .then_some(())
            .and(self.npcs.ambient_engage_owner);
        let release_held = self.ambient_engage_release_held(player_engaged);
        let handed_free = self.ambient_engage_handed_free(owner_before, player_engaged);
        // A touch on a talk proxy engages the player ahead of the walk, and
        // the proxy's record drops the bit at its own node when it ends on
        // its `21`; the speaker raises it again on its own visit
        // (`World::note_talk_hand_off`). So on the touch pass the streams
        // ahead of the proxy stand and those behind it run: `koin1`'s flat
        // `17`, pacing ahead of its counter's proxies, stops on the touch,
        // and `bubu1`'s flat `44`, behind the Genesis Tree's, takes its step.
        let handing = self
            .npcs
            .talk_handed_at
            .filter(|&(at, _)| at == self.frame)
            .map(|(_, proxy)| self.ambient_channels_ahead_of(Some(Owner::Placement(proxy))));
        if handing.is_some() {
            // The proxy's record is over, as a handing object's is, so the
            // next pass frees the streams ahead of the speaker
            // (`Self::ambient_engage_handed_free`): behind `bubu1`'s flat
            // `57`, flat `44` stands on the touch and steps on that pass.
            self.npcs.ambient_engaged = true;
            self.npcs.ambient_engage_owner = Some(Owner::Object);
        }
        let handing = handing.unwrap_or_default();
        // A speaker behind its proxy raises the bit again further down the
        // same walk, so the streams between the two run on the touch pass:
        // `jiji`'s flat `15`, behind flat `14`, ends its leg on it.
        let passed_free = self
            .npcs
            .talk_passed_at
            .take_if(|(at, _)| *at == self.frame)
            .map(|(_, slots)| slots)
            .unwrap_or_default();
        // A flag the talker's record wrote this pass reaches the streams from
        // its node on: `rugi`'s spinners (flats `40..=43`, `64` a pass) stop
        // on the variant flag a talk with one of them sets, and the ones
        // ahead of it take one more step.
        // REF: FUN_80039B7C, FUN_8002519C, FUN_80038158 (0x800381F8)
        let ahead_of_write = self.npcs.flags_ahead_of_talker.take().map(|(at, bank)| {
            let slots = self.ambient_channels_ahead_of(Some(Owner::Placement(at)));
            (slots, bank)
        });
        for slot in slots {
            // A retired actor is off the list `FUN_8002519C` walks: no driver
            // tick, no stream. Its tail-section-1 record restarts if `4C D2`
            // seats it again.
            if self
                .field_vm
                .retired_placements
                .contains(&usize::from(slot))
            {
                continue;
            }
            // Re-select against the live system-flag bank before stepping.
            let pick = self.npcs.ambient.get(&slot).and_then(|c| {
                c.select_variant(|f| match &ahead_of_write {
                    Some((ahead, bank)) if ahead.contains(&slot) => World::flag_in_bank(bank, f),
                    _ => self.system_flag_test(f),
                })
            });
            let Some(pick) = pick else { continue };
            // The walker's own collision-exempt bits, off its live placement
            // context (op `0x31` sets them).
            let blocking = AmbientPlayerProbe {
                player,
                exempt: self.field_channel_flags(slot) & 3 != 0,
            };
            let seat = self.npcs.positions.get(&slot).copied();
            let published_heading = self.npcs.headings.get(&slot).copied();
            // The pair a field-VM `4C 81` (or this stream, last tick) left on
            // the actor's one `+0x74` / `+0x78` record.
            let tint_seat = self
                .field_vm
                .actor_tints
                .get(&legaia_engine_field::object_tint::ActorTintKey::Npc(
                    usize::from(slot),
                ))
                .map(|t| (t.colour, t.blend));
            let chan_flags = self.field_channel_flags(slot);
            let Some(chan) = self.npcs.ambient.get_mut(&slot) else {
                continue;
            };
            // Retail has one position: the walk ops read and write the live
            // `+0x14` / `+0x18` that a script's `0x23` seat, a cross-context
            // walk or a teleport also write. While the mirror is live the
            // VM's copy equals the published seat unless some other writer
            // moved the actor, so adopt the seat - otherwise the next walk
            // step re-publishes the VM's stale coordinates and the actor
            // snaps back to where it wandered before the script placed it
            // (`conc3`'s cast, seated by `A3 2B 1A 1C`, was back in its
            // off-stage wander box a few hundred frames later and walked the
            // whole map to its mark). With the mirror off the two are
            // allowed to drift (see above), so the seat is not adopted.
            if live_walk && let Some((sx, sz)) = seat {
                chan.vm.x = sx;
                chan.vm.z = sz;
            }
            // The heading is the same one word, `+0x26`: the talk snap
            // (`0x80039F48..`) and its restore (`0x80039CE8` `lhu 0x5a` /
            // `sh 0x26`) and a script's turn write it, and the stream's next
            // turn starts from what they left. The port's other writers
            // publish into `FieldNpcState::headings` only, so adopt a
            // published heading the VM's does not hold (masked: a ramp's raw
            // out-of-range value already publishes as its own). Left on its
            // own copy, a wanderer addressed mid-turn restarted its turn
            // from the talk's bearing, not from the pose the restore put
            // back, and turned the other way round
            // (`town01_npc16_dialogue_first_page`'s flat `52`).
            // REF: FUN_80039B7C
            if live_walk && let Some(h) = published_heading {
                let retail = (h as u16).wrapping_sub(0x800) & 0x0FFF;
                if chan.vm.heading & 0x0FFF != retail {
                    chan.vm.heading = retail;
                }
            }
            // Split the borrow across the struct's fields so the bytecode can
            // be read while the VM is stepped - no per-frame clone.
            let FieldNpcAmbient {
                variants,
                live,
                vm,
                defers,
                ..
            } = chan;
            // The stream's deferral gate (`FieldNpcAmbient::defers`): with
            // `+0x8A` bit 0 set the interpreter returns before its first op
            // while the player is engaged, the actor's own script or walk
            // kernel holds it (`+0x10 & 0x500`), or it stands on the off-map
            // park - the variant preamble included. The ramp pool is its own actor
            // and keeps running.
            // REF: FUN_80038158 (0x80038188..0x800381F4)
            let defer = FieldNpcAmbient::defer_gate(
                *defers,
                (player_engaged && !handed_free.contains(&slot) && !passed_free.contains(&slot))
                    || release_held.contains(&slot)
                    || handing.contains(&slot)
                    || talker == Some(slot),
                chan_flags,
                seat,
            );
            if !defer && *live != Some(pick) {
                *live = Some(pick);
                vm.rebind_variant();
            }
            let Some((_, code)) = variants.get(live.unwrap_or(pick)) else {
                continue;
            };
            let before = vm.heading;
            // Retail's `0x10` / `0x11` / `0x12` arms address the scratchpad
            // global flag word directly, so the channel carries a copy for
            // the tick and the drain below writes any change back. One
            // channel ticks at a time, so no two can race the word.
            vm.globals = globals_in;
            // Retail reaches this VM only through the field-actor driver
            // `FUN_8003BC08`, whose dispatch skips it on a set global freeze
            // (`_DAT_1F800394 & 0x400`) or a set `+0x10 & 8` on the actor -
            // both words the channel carries (`globals`, `actor_flags`). The
            // scene bracket guard is never held across a frame, and every
            // ambient channel has a stream bound, so those two inputs are
            // constant here. The ramp pool is its own actor and keeps
            // running either way.
            let suppressed = globals_in & legaia_engine_field::camera::CAMERA_HOLD_FLAG != 0;
            // Op `0x0C` reads the live `+0x78` to pick its arm and ramps
            // from the live `+0x74` / `+0x78` (`0x80039220`): on retail's one
            // record that is whatever wrote last, the entry script's `4C 81`
            // included. Adopt the published pair so the stream's first fade
            // starts where the actor stands (`bubu2`'s NPC 7, tinted
            // `0x9B5050` at `3000` by its entry script, used to dip to
            // untinted and fade back in when its `0x3D4` pulse started).
            if let Some((colour, blend)) = tint_seat {
                vm.tint = colour;
                vm.blend = blend;
            }
            let tint_in = (vm.tint, vm.blend);
            let plan = legaia_engine_motion_vm::motion_vm::field_actor_plan(
                legaia_engine_motion_vm::motion_vm::FieldActorInputs {
                    lifetime: vm.move_pair.unwrap_or(0),
                    flags: vm.actor_flags,
                    field_8e: 0,
                    path_target_present: false,
                    scripted_present: true,
                    ambient_gate: self.party.scene_save_allowed,
                    frame_step: speed,
                    scene_guard_clear: true,
                    global_suppress: suppressed,
                },
            );
            // The ops draw from the one process-wide seed: lend the world's
            // stream for the tick and take it back
            // ([`legaia_engine_field::camera::Camera::tick_on_stream`] is
            // the same seam).
            // REF: FUN_80056798
            if plan.dispatch.run_scripted && !defer {
                vm.rng = self.npcs.ambient_rng_detour.unwrap_or(self.rng_state);
                vm.tick_with(code, speed, &blocking);
                match &mut self.npcs.ambient_rng_detour {
                    Some(detour) => *detour = vm.rng,
                    None => self.rng_state = vm.rng,
                }
            } else {
                vm.moved = false;
                vm.tick_ramps(speed);
            }
            let moved = vm.moved && live_walk;
            let (nx, nz) = (vm.x, vm.z);
            let anim = vm.requested_move;
            let globals_out = vm.globals;
            let scale_out = vm.scale;
            let tilt_out = (vm.pitch, vm.roll);
            let tint_out = (vm.tint, vm.blend);
            let effects: Vec<_> = std::mem::take(&mut vm.effects);
            // A walk op's heading write is walk-direction-implied facing: it
            // only means anything alongside the step it accompanies. With the
            // walking suppressed it must be suppressed too, or the NPC pivots
            // on the spot through a motion it never performs - and in the
            // scene this matters most (`town01`) the fresh-game variants
            // author no turning at all, so that pivot would be pure artefact.
            // The `0x04` / `0x0D` ramps are ambient turning in their own
            // right and keep mirroring either way.
            let turned = vm.heading != before && (live_walk || !vm.walk_yaw);
            let engine_heading = vm.render_heading().wrapping_add(0x800) & 0x0FFF;
            if moved {
                // Retail's walk ops write the live `+0x14`/`+0x18`, which
                // every downstream probe reads: the NPC's own collision box,
                // the interact box, and the renderer's placement.
                self.npcs.positions.insert(slot, (nx, nz));
            }
            // The move-table consumer `FUN_800204F8`, which the same driver
            // dispatches after the scripted VM whenever `+0x5C > 0` and the
            // global freeze is down. It restarts the clip only on a changed
            // request ([`Self::carry_npc_run_anim`]'s `+0x5E` test), so it
            // runs every tick: a walker requests its walk anim on each step
            // and its standing move at the leg's end or when a step is
            // blocked, and a request the motion-pause kick
            // ([`Self::kick_field_npc_motion_pause`]) left is played unless
            // this tick's ops overwrote it first - retail's order. Gated with
            // the walk mirror: with the liveliness off no walk is published,
            // so no walk cycle may play in place either.
            if live_walk
                && !suppressed
                && let Some(id) = anim
            {
                self.carry_npc_run_anim(slot, id);
            }
            if turned {
                self.npcs.headings.insert(slot, engine_heading as i16);
            }
            // The other two of the actor's three authored angles. Retail's
            // per-actor render dispatcher hands `actor+0x24` whole to the
            // three-angle composer (`addiu a0,s0,0x24` / `jal 0x80026988` at
            // `0x8001af04` in `FUN_8001ADA4`), so the `0x15` / `0x16` tweens
            // are a draw input exactly as the `+0x26` heading is. Only a
            // non-zero pair is published: a slot that never tweened keeps no
            // entry, which is what lets both hosts' yaw-only fast path stay
            // the common case.
            if tilt_out != (0, 0) {
                self.npcs.tilts.insert(slot, tilt_out);
            } else {
                self.npcs.tilts.remove(&slot);
            }
            self.apply_ambient_motion_effects(slot, &effects);
            if globals_out != globals_in {
                self.flags.story_flags = globals_out;
                globals_in = globals_out;
            }
            // Retail has one actor record; the engine splits the field-VM
            // channel's copy of `+0x72` from the ambient channel's. Publish
            // the ambient write into the field-VM channel so
            // `World::field_npc_render_scale` - the one accessor both the
            // native window and the browser play page consult before drawing
            // an NPC - sees a `0x14` tween.
            if let Some(scale) = scale_out {
                self.publish_ambient_render_scale(slot, scale);
            }
            // The same one-record split for op `0x0C`'s `+0x74` / `+0x78`
            // pair: publish a changed pair where both hosts read an NPC's
            // draw tint ([`Self::field_npc_draw_tint`]).
            if tint_out != tint_in {
                self.publish_ambient_tint(
                    legaia_engine_field::object_tint::ActorTintKey::Npc(usize::from(slot)),
                    tint_out,
                );
            }
        }
    }

    /// Publish a scripted-motion channel's op-`0x0C` write - retail's
    /// `actor+0x74` tint and `+0x78` draw-mode word, the two arguments the
    /// field actor draws hand the mesh submit `FUN_80043390`
    /// (`lw a1,0x74(s0)` / `lhu a2,0x78(s0)` at `0x8001B46C` and
    /// `0x8001BC7C`) - into the store the hosts' draw tint accessors read.
    ///
    /// Retail has one actor record that the field VM's `4C 81` and this op
    /// both write; the port keeps the field-VM pair on the channel or in
    /// [`super::super::FieldVmState::actor_tints`] and the motion VM's on
    /// its own channel, so the publish is last-writer-wins: it runs only on
    /// a tick that changed the motion VM's pair. The motion VM's own ramp
    /// pool already advances the pair, so the published value lands
    /// outright (no second tween).
    ///
    /// An object's pair goes onto its object-bind channel's context when
    /// one exists (what [`Self::object_draw_tints`] reads first), else into
    /// the actor tint table under [`ActorTintKey::Object`].
    ///
    /// [`ActorTintKey::Object`]: legaia_engine_field::object_tint::ActorTintKey::Object
    // REF: FUN_8001ADA4 (0x8001B46C..0x8001B474), FUN_8001B964 (0x8001BC7C..0x8001BC84)
    pub(in crate::world::field_movement) fn publish_ambient_tint(
        &mut self,
        key: legaia_engine_field::object_tint::ActorTintKey,
        (colour, blend): (u32, u16),
    ) {
        use legaia_engine_field::object_tint::{ActorTint, ActorTintKey};
        let colour = colour & 0x00FF_FFFF;
        if let ActorTintKey::Object(r) = key
            && let Some(c) = self
                .field_vm
                .channels
                .iter_mut()
                .find(|c| c.object_bind && c.placement_index == usize::from(r))
        {
            c.ctx.field_74 = colour;
            c.ctx.field_78 = blend;
            self.field_vm.actor_tints.remove(&key);
            return;
        }
        self.field_vm.actor_tints.insert(
            key,
            ActorTint {
                colour,
                blend,
                ..ActorTint::default()
            },
        );
    }

    /// The live `(pitch, roll)` of a field NPC's actor draw - retail
    /// `actor+0x24` / `actor+0x28`, in the same 12-bit angle space as
    /// [`crate::world::FieldNpcState::headings`].
    ///
    /// Two writers share the words: the scripted-motion channel's tweens
    /// (ops `0x15` / `0x16`, published in [`crate::world::FieldNpcState::tilts`])
    /// and the field VM's `4C 43` / `4C 44` on the placement's context
    /// (written or tweened, `0x801E1234..0x801E12A0`). Retail has one actor
    /// record, so the angle each one last wrote draws, word by word. The
    /// disc-wide census (`crates/engine-scene/tests/ambient_motion_op_census_disc.rs`)
    /// finds op `0x15` authored at zero sites and op `0x16` at 45, all in
    /// `juui1`, so the channel never writes the pitch: a zero channel pitch
    /// is no write, and the field VM's `+0x24` draws under the channel's
    /// roll. `juui1` `P2[0]` turns all three party members with
    /// `CC 09..0B 43 B8 0B 2C 01` while the channel rolls two of them;
    /// taking the channel's pair whole dropped the turn on those two.
    ///
    /// `None` when neither writer holds an angle, which is the ordinary case,
    /// so a host may keep its cheap yaw-only model build for `None` and
    /// compose the full `Rx * Ry * Rz` (`FUN_80026988`) only here.
    ///
    /// REF: FUN_8001ADA4, FUN_80026988
    pub fn field_npc_tilt(&self, slot: u8) -> Option<(i16, i16)> {
        let vm = self
            .field_vm
            .channels
            .iter()
            .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
            .map(|c| (c.ctx.field_24, c.ctx.field_28));
        match self.npcs.tilts.get(&slot) {
            Some(&(pitch, roll)) => {
                let pitch = if pitch != 0 {
                    pitch
                } else {
                    vm.map_or(0, |(p, _)| p)
                };
                Some((pitch, roll))
            }
            None => vm.filter(|&t| t != (0, 0)),
        }
    }

    /// Publish an ambient channel's `actor+0x72` write into the field-VM
    /// channel both hosts already read through
    /// [`Self::field_npc_render_scale`].
    pub(in crate::world::field_movement) fn publish_ambient_render_scale(
        &mut self,
        slot: u8,
        scale: u16,
    ) {
        let idx = usize::from(slot);
        if let Some(c) = self
            .field_vm
            .channels
            .iter_mut()
            .find(|c| !c.object_bind && c.placement_index == idx)
        {
            c.ctx.field_72 = scale;
        }
    }

    /// Drain one ambient channel's per-tick side effects, in the order the
    /// VM queued them.
    ///
    /// Every variant with an engine mechanism is applied here:
    ///
    /// - [`AmbientEffect::ModelSwap`] records the new id on
    ///   [`crate::world::FieldNpcState::models`], which is the port's stand-in
    ///   for retail's `actor[+0x64]` store: retail's `FUN_80024E08` writes the
    ///   id onto the actor and reloads the mesh, while the port's hosts hold
    ///   the uploaded mesh themselves and read the id back through
    ///   [`World::field_npc_live_model`]. Nothing is resident to re-bind *to*
    ///   in the placements a host already uploaded - the disc census
    ///   (`ambient_motion_op_census_disc`) measures 215 authored sites over
    ///   four scenes and zero of them names a model some placement in the same
    ///   scene binds - so the bytes come from the scene's own model bank
    ///   ([`legaia_engine_scene::model_bank::SceneModelBank`]) instead.
    /// - [`AmbientEffect::MoveImage`] is applied: it is the same libgpu blit
    ///   the field VM's `4C 60` emitter queues, so it goes on the same
    ///   [`crate::world::AmbientFxState::script_vram_moves`] queue, which
    ///   both hosts already drain into their software VRAM
    ///   ([`Self::apply_script_vram_moves`]). The disc carries 24 `0x13`
    ///   sites, all in `edkorout`.
    ///
    /// [`AmbientEffect::SfxCue`] runs the enqueue half of `FUN_80035B50` -
    /// the same cursor / parked-slot / delay-table update the field VM's op
    /// `0x36` sub-`0` runs - so a scripted beat's cue parks the slot a
    /// following op-`0x36` sub-`4` delay write then targets - and queues the
    /// cue **id** as a [`legaia_engine_system::sound_state::SfxRingOp::Push`] for the host's audio
    /// ring, which both hosts drain and play.
    ///
    /// [`AmbientEffect::ModelSwap`]: legaia_engine_motion_vm::ambient_motion_ops::AmbientEffect::ModelSwap
    /// [`AmbientEffect::MoveImage`]: legaia_engine_motion_vm::ambient_motion_ops::AmbientEffect::MoveImage
    /// [`AmbientEffect::SfxCue`]: legaia_engine_motion_vm::ambient_motion_ops::AmbientEffect::SfxCue
    // REF: FUN_80035B50 (the enqueue the `SfxCue` arm reproduces)
    pub(in crate::world::field_movement) fn apply_ambient_motion_effects(
        &mut self,
        slot: u8,
        effects: &[legaia_engine_motion_vm::ambient_motion_ops::AmbientEffect],
    ) {
        use legaia_engine_motion_vm::ambient_motion_ops::AmbientEffect as Fx;
        for fx in effects {
            match *fx {
                Fx::SystemFlagSet(idx) => self.system_flag_set(idx),
                Fx::SystemFlagClear(idx) => self.system_flag_clear(idx),
                Fx::Teleport { x, z, .. } => {
                    // Not gated on the liveliness toggle: retail's `0x0F` is
                    // scripted placement, not ambient walking, and the
                    // spawn-prologue parks depend on it landing.
                    self.npcs.positions.insert(slot, (x, z));
                }
                Fx::SfxCue(id) => {
                    let cursor = self.audio.sfx_cue_cursor;
                    self.audio.sfx_cue_cursor = self.audio.sfx_cue_delays.park(cursor);
                    self.audio.sfx_parked_slot = cursor;
                    // `jal 0x80035B50` at `0x80039178`: the id reaches the
                    // host ring, which plays it.
                    self.audio
                        .sfx_ring_ops
                        .push(legaia_engine_system::sound_state::SfxRingOp::Push(id));
                }
                Fx::MoveImage { rect, dx, dy } => {
                    // The same libgpu blit the field VM's `4C 60` emitter
                    // queues, so it goes on the same queue - which both hosts
                    // already drain into their software VRAM
                    // (`World::apply_script_vram_moves`). `dx` / `dy` are
                    // `MoveImage`'s destination ORIGIN, not a delta, which is
                    // also how the `4C 60` operand words read.
                    let clamp = |v: u16| i16::try_from(v).unwrap_or(i16::MAX);
                    self.queue_script_vram_move([
                        clamp(rect[0]),
                        clamp(rect[1]),
                        clamp(rect[2]),
                        clamp(rect[3]),
                        dx,
                        dy,
                    ]);
                }
                Fx::ModelSwap { bank, offset } => {
                    // Back to the raw operand space both pool consumers
                    // index, which is what a host resolves through
                    // `model_bank::resolve_model_id`. The VM already applied
                    // the `0xF0` split; re-adding the threshold on the
                    // special arm is its inverse, not a second decode.
                    use legaia_engine_motion_vm::ambient_motion_ops::ModelBank as VmBank;
                    let id = match bank {
                        VmBank::Scene => offset,
                        VmBank::Special => offset.wrapping_add(
                            legaia_engine_scene::model_bank::SPECIAL_MODEL_THRESHOLD as i16,
                        ),
                    };
                    self.set_field_npc_live_model(slot, id);
                }
                Fx::BitTargetFault => {}
            }
        }
    }

    /// Object `record`'s live `+0x26`: its object-bind channel's context
    /// word, else the heading its stream last wrote
    /// ([`crate::world::FieldNpcState::object_headings`]), else its bind-time
    /// `.MAP` yaw; `None` for a record with no bind.
    pub(crate) fn object_live_heading(&self, record: usize) -> Option<u16> {
        self.field_vm
            .channels
            .iter()
            .find(|c| c.object_bind && c.placement_index == record)
            .map(|c| c.ctx.field_26)
            .or_else(|| self.npcs.object_headings.get(&record).copied())
            .or_else(|| self.object_bind_rot(record).map(|r| r[1]))
    }

    /// Store a heading object `record`'s stream turned it to, on the one
    /// `+0x26` its draw reads ([`Self::object_draw_turns`]).
    ///
    /// REF: FUN_80038158 (op `0x04` writes `+0x26`, `0x800385D0..0x800386A0`),
    /// FUN_8001ADA4 (the case-5 draw composes `+0x24..+0x28`)
    pub(crate) fn publish_object_heading(&mut self, record: usize, heading: u16) {
        match self
            .field_vm
            .channels
            .iter_mut()
            .find(|c| c.object_bind && c.placement_index == record)
        {
            Some(c) => c.ctx.field_26 = heading,
            None => {
                self.npcs.object_headings.insert(record, heading);
            }
        }
    }

    /// Step the placed objects' scripted-motion streams
    /// ([`crate::world::FieldNpcState::object_ambient`]) one actor game tick.
    /// Three of its writes draw: the model swap (op `0x0E`, into
    /// [`crate::world::FieldNpcState::object_models`]), the tint fade
    /// (op `0x0C`, through [`Self::publish_ambient_tint`] into
    /// [`Self::object_draw_tints`]) - the disc binds `0x0C` streams to
    /// objects in `ropeway` / `ropeway2`, `taiku`, `koin3` and `other7` -
    /// and the heading (`+0x26`, [`Self::publish_object_heading`]): `conc3`'s
    /// Mist ring over the plaza basin (record `18`) turns half a circle every
    /// twelve ticks on two op-`0x04` legs, `04 04 0C` / `04 00 0C`.
    ///
    /// REF: FUN_80038158, FUN_8003BC08 (the same per-actor driver as the
    /// placements' streams)
    pub(in crate::world::field_movement) fn tick_object_ambient(&mut self) {
        if self.npcs.object_ambient.is_empty() {
            return;
        }
        let speed = self.clock.frame_step.max(1);
        let probe = AmbientPlayerProbe {
            player: None,
            exempt: true,
        };
        let suppressed =
            self.flags.story_flags & legaia_engine_field::camera::CAMERA_HOLD_FLAG != 0;
        let records: Vec<usize> = self.npcs.object_ambient.keys().copied().collect();
        for record in records {
            let pick = self
                .npcs
                .object_ambient
                .get(&record)
                .and_then(|c| c.select_variant(|f| self.system_flag_test(f)));
            let Some(pick) = pick else { continue };
            // The object's live `+0x74` / `+0x78`, where
            // `Self::object_draw_tints` reads it: its object-bind channel's
            // context, else the actor tint table (see the NPC loop above).
            let tint_seat = self
                .field_vm
                .channels
                .iter()
                .find(|c| c.object_bind && c.placement_index == record)
                .map(|c| (c.ctx.field_74 & 0x00FF_FFFF, c.ctx.field_78))
                .or_else(|| {
                    let r = u16::try_from(record).ok()?;
                    self.field_vm
                        .actor_tints
                        .get(&legaia_engine_field::object_tint::ActorTintKey::Object(r))
                        .map(|t| (t.colour, t.blend))
                });
            // The object's live `+0x26`: its stream's heading ops ramp the
            // actor's own word, which a field script may have turned too.
            let heading_in = self.object_live_heading(record);
            let Some(chan) = self.npcs.object_ambient.get_mut(&record) else {
                continue;
            };
            let FieldNpcAmbient {
                variants, live, vm, ..
            } = chan;
            if *live != Some(pick) {
                *live = Some(pick);
                vm.pc = 0;
                vm.cursor = 0;
            }
            let Some((_, code)) = variants.get(pick) else {
                continue;
            };
            if suppressed {
                continue;
            }
            if let Some((colour, blend)) = tint_seat {
                vm.tint = colour;
                vm.blend = blend;
            }
            let tint_in = (vm.tint, vm.blend);
            if let Some(h) = heading_in {
                vm.heading = h;
            }
            let heading_before = vm.heading;
            vm.rng = self.rng_state;
            vm.tick_with(code, speed, &probe);
            self.rng_state = vm.rng;
            let tint_out = (vm.tint, vm.blend);
            let heading_out = vm.heading;
            let effects = std::mem::take(&mut vm.effects);
            if heading_out != heading_before {
                self.publish_object_heading(record, heading_out);
            }
            if tint_out != tint_in
                && let Ok(r) = u16::try_from(record)
            {
                self.publish_ambient_tint(
                    legaia_engine_field::object_tint::ActorTintKey::Object(r),
                    tint_out,
                );
            }
            for fx in effects {
                if let legaia_engine_motion_vm::ambient_motion_ops::AmbientEffect::ModelSwap {
                    bank,
                    offset,
                } = fx
                {
                    use legaia_engine_motion_vm::ambient_motion_ops::ModelBank as VmBank;
                    let id = match bank {
                        VmBank::Scene => offset,
                        VmBank::Special => offset.wrapping_add(
                            legaia_engine_scene::model_bank::SPECIAL_MODEL_THRESHOLD as i16,
                        ),
                    };
                    self.npcs.object_models.insert(record, id);
                }
            }
        }
    }
}

#[cfg(test)]
mod release_hold_tests {
    use crate::world::{AmbientEngageOwner, World};

    fn world_with_order(order: &[u8]) -> World {
        let mut w = World::new();
        w.npcs.ambient_order = order.to_vec();
        w.npcs.ambient_engaged = true;
        w
    }

    #[test]
    fn a_talkers_release_holds_the_list_ahead_of_it() {
        let mut w = world_with_order(&[1, 3, 9, 2, 5]);
        w.npcs.ambient_engage_owner = Some(AmbientEngageOwner::Placement(9));
        let held = w.ambient_engage_release_held(false);
        assert_eq!(held.into_iter().collect::<Vec<_>>(), vec![1, 3]);
        assert_eq!(w.npcs.ambient_engage_owner, None, "the release is one pass");
    }

    #[test]
    fn a_boxless_record_owner_comes_off_the_heading_save() {
        // A touch record that holds the player with no box up: the engaged
        // pass names its placement by the touch's heading save.
        let mut w = world_with_order(&[1, 3, 9, 2, 5]);
        w.npcs.facing_save = Some((9, 0));
        assert!(w.ambient_engage_release_held(true).is_empty());
        assert_eq!(
            w.npcs.ambient_engage_owner,
            Some(AmbientEngageOwner::Placement(9))
        );
        w.npcs.facing_save = None;
        let held = w.ambient_engage_release_held(false);
        assert_eq!(held.into_iter().collect::<Vec<_>>(), vec![1, 3]);
    }

    #[test]
    fn a_streamless_owner_holds_the_lower_slots_still_in_spawn_order() {
        // `town0c`: slot 21 runs its record and has no stream; 40 and 3 were
        // seated to the tail.
        let mut w = world_with_order(&[5, 9, 13, 24, 37, 40, 3]);
        w.npcs.ambient_engage_owner = Some(AmbientEngageOwner::Placement(21));
        let held = w.ambient_engage_release_held(false);
        assert_eq!(held.into_iter().collect::<Vec<_>>(), vec![5, 9, 13]);
    }

    #[test]
    fn a_relinked_streamless_owner_holds_everything_linked_before_it() {
        // `conc3`: slot 34 runs its record, has no stream and was seated to
        // the tail behind 30; 4 was seated after it.
        let mut w = world_with_order(&[9, 31, 40, 30, 4]);
        w.npcs.tail_relinks = vec![30, 34, 4];
        w.npcs.ambient_engage_owner = Some(AmbientEngageOwner::Placement(34));
        let held = w.ambient_engage_release_held(false);
        assert_eq!(held.into_iter().collect::<Vec<_>>(), vec![9, 30, 31, 40]);
    }

    #[test]
    fn an_objects_release_holds_the_placements_still_in_spawn_order() {
        // `town01`: 2, 37, 39, 43, 47 never relinked; 16.. were seated to the
        // tail; the object nodes sit between the two.
        let mut w = world_with_order(&[2, 37, 39, 43, 47, 16, 12, 17, 13, 14, 19]);
        w.npcs.ambient_engage_owner = Some(AmbientEngageOwner::Object);
        let held = w.ambient_engage_release_held(false);
        assert_eq!(
            held.into_iter().collect::<Vec<_>>(),
            vec![2, 37, 39, 43, 47]
        );
    }

    #[test]
    fn a_fully_spawn_ordered_list_is_all_ahead_of_an_object() {
        let mut w = world_with_order(&[1, 2, 3]);
        w.npcs.ambient_engage_owner = Some(AmbientEngageOwner::Object);
        assert_eq!(w.ambient_engage_release_held(false).len(), 3);
    }

    #[test]
    fn a_relinked_channel_is_behind_an_object_though_the_streams_ascend() {
        // `town0b`: 59 and up were seated to the tail, behind the door.
        let mut w = world_with_order(&[39, 50, 59, 84]);
        w.npcs.tail_relinks = vec![58, 48, 59, 84];
        w.npcs.ambient_engage_owner = Some(AmbientEngageOwner::Object);
        let held = w.ambient_engage_release_held(false);
        assert_eq!(held.into_iter().collect::<Vec<_>>(), vec![39, 50]);
    }

    #[test]
    fn no_owner_or_no_release_holds_nothing() {
        let mut w = world_with_order(&[1, 2, 3]);
        assert!(
            w.ambient_engage_release_held(false).is_empty(),
            "a release between passes holds no channel"
        );
        let mut w = world_with_order(&[1, 2, 3]);
        w.npcs.ambient_engaged = false;
        w.npcs.ambient_engage_owner = Some(AmbientEngageOwner::Placement(2));
        assert!(
            w.ambient_engage_release_held(false).is_empty(),
            "no transition, nothing held"
        );
        assert_eq!(w.npcs.ambient_engage_owner, None);
    }

    /// `rugi`'s spinners: a talk with the middle one raises the flag that
    /// stops them all, and the one ahead of it on the list takes one more
    /// step.
    #[test]
    fn a_talkers_flag_write_reaches_the_streams_from_its_node_on() {
        let mut w = world_with_order(&[1, 2, 3]);
        w.npcs.ambient_engaged = false;
        for slot in [1u8, 2, 3] {
            // `[05 10 01]` under the flag, `[04 02 10 01]` (a turn) without.
            let stream = crate::world::FieldNpcAmbient {
                defers: false,
                walks: false,
                variants: vec![
                    (0x064A, vec![0x05, 0x10, 0x01]),
                    (
                        legaia_scene_formats::man_motion::SELECTOR_DEFAULT,
                        vec![0x04, 0x02, 0x10, 0x01],
                    ),
                ],
                live: Some(1),
                vm: legaia_engine_motion_vm::ambient_motion::AmbientMotion::new(slot.into(), 0),
            };
            w.npcs.ambient.insert(slot, stream);
        }
        w.noting_flags_ahead_of(Some(2), |w| w.system_flag_set(0x064A));
        w.tick_field_npc_ambient();
        let live = |w: &World, s: u8| w.npcs.ambient[&s].live;
        assert_eq!([1, 2, 3].map(|s| live(&w, s)), [Some(1), Some(0), Some(0)]);
        w.tick_field_npc_ambient();
        assert_eq!(live(&w, 1), Some(0));
    }

    #[test]
    fn an_engaged_tick_holds_nothing_and_keeps_the_owner() {
        let mut w = world_with_order(&[1, 2, 3]);
        w.npcs.ambient_engage_owner = Some(AmbientEngageOwner::Placement(1));
        assert!(w.ambient_engage_release_held(true).is_empty());
        assert_eq!(
            w.npcs.ambient_engage_owner,
            Some(AmbientEngageOwner::Placement(1))
        );
    }
}

#[cfg(test)]
mod walk_on_spawn_tests {
    use crate::world::World;

    fn crossing_world() -> World {
        let mut w = World::new();
        w.player_actor_slot = Some(1);
        let a = w.spawn_actor(1);
        // Tile (10, 12).
        a.move_state.world_x = 10 * 128 + 64;
        a.move_state.world_z = 12 * 128 + 64;
        w.clock.game_tick_fired = true;
        w.npcs.walk_on_spawn_tiles = vec![(10, 12)];
        w.npcs.walk_on_last_tile = Some((9, 12));
        w
    }

    #[test]
    fn a_spawning_crossing_holds_the_streams_for_the_dispatch() {
        let mut w = crossing_world();
        assert!(w.walk_on_spawn_due());
        // A scene's arrival has no tile stored yet, and its record runs ahead
        // of the placements all the same.
        w.npcs.walk_on_last_tile = None;
        assert!(w.walk_on_spawn_due());
    }

    #[test]
    fn no_crossing_or_no_seat_holds_nothing() {
        let mut w = crossing_world();
        w.npcs.walk_on_last_tile = Some((10, 12));
        assert!(!w.walk_on_spawn_due(), "the same tile is no crossing");
        let mut w = crossing_world();
        w.npcs.walk_on_spawn_tiles = vec![(11, 12)];
        assert!(!w.walk_on_spawn_due(), "a tile with no spawning record");
        let mut w = crossing_world();
        w.clock.game_tick_fired = false;
        assert!(!w.walk_on_spawn_due(), "a vsync that opens no frame");
        let mut w = crossing_world();
        w.actors[1].move_state.flags |= legaia_engine_field::field_warp_tile::MOVEMENT_LOCK;
        assert!(
            !w.walk_on_spawn_due(),
            "the player's movement lock spends it"
        );
    }

    #[test]
    fn owed_streams_run_once() {
        let mut w = crossing_world();
        w.npcs.ambient_owed = true;
        w.run_owed_field_npc_ambient();
        assert!(!w.npcs.ambient_owed);
    }
}

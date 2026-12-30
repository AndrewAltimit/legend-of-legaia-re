//! The **field frame tail**: the per-sim-tick work that follows the scene tick
//! on every play host, held here so both hosts run one body instead of two
//! copies that drift.
//!
//! Each play host (the native `play-window` and the browser play page) runs
//! the scene tick and then a tail of world-side steps. Those tails were
//! written twice and had drifted in three ways that each changed what the
//! player sees:
//!
//! - The native window's opening-narration arm returned straight after the
//!   scene tick, so during the crawl and the title card it skipped the effect
//!   scene-graphs, the scripted CLUT / VRAM effects and the ANIMATE cue drain
//!   the page ran every tick.
//! - The native window drained ANIMATE cues (op `0x4B` for NPCs, the
//!   `A2 F8` ExecMove pokes for the player) only while the world was in
//!   `SceneMode::Field`, inside its draw pass; the page drained them every
//!   tick. A cue raised off the field sat in the queue and fired on a later
//!   field frame.
//! - The native CLUT-effect step skipped every call when four effect lists
//!   were empty, and its emptiness test left out the `4C DB` blend fades, so a
//!   scene whose only live effect was a blend fade never stepped it; the
//!   skipped calls also left each list's tick backlog undrained, so a fade
//!   spawned later started that many ticks in.
//!
//! The kernels below are what a host calls; what stays host-side is only what
//! the host owns (GPU uploads, its posed-mesh memo). The NPC clip players are
//! the world's ([`World::run_field_npc_clips`]): both hosts draw from them and
//! the frame-cost model poses by them, headless or not.

use legaia_actor_formats::player_anm::PlayerAnmBundle;

use super::World;
use legaia_engine_field::field_anim::FieldClipPlayer;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_scene::field_env::{ANIM_CLAMP, PropAnim};

/// The anim-speed step every host ticks the effect scene-graphs at - the
/// per-part wait-timer drain `0x0400` both hosts already passed by hand.
pub const EFFECT_SCENE_GRAPH_STEP: u16 = 0x0400;

/// One NPC whose clip an op-`0x4B` ANIMATE cue re-targeted this tick: the
/// resolved player, which [`World::run_field_npc_clips`] swaps into the
/// world's set.
pub struct NpcClipRetarget {
    /// The placement slot the cue names.
    pub slot: u8,
    /// The clip the cue's anim id resolves to, rewound to frame 0.
    pub player: FieldClipPlayer,
}

/// What [`World::step_world_frame_tail`] hands back: the half of each duty a
/// host that draws or sounds the world still owns. A headless driver drops
/// all of it - the world side already ran.
#[derive(Default)]
pub struct WorldFrameTail {
    /// The sound cue of the move-FX this tick spawned, for the host's SFX
    /// scheduler (retail's dispatch decode `classify_cue`).
    pub move_fx_cue: Option<u8>,
    /// The battle effect-script spawns routed this tick, for a host's log.
    pub routed_effect_spawns: Vec<super::RoutedEffectSpawn>,
    /// The slots whose clip this tick's ANIMATE cues re-targeted (the world
    /// already swapped and stepped their players).
    pub npc_retargets: Vec<u8>,
}

impl World {
    /// The world-side half of the per-sim-tick tail both play hosts run after
    /// the scene tick, in the native window's order: seat the pending move-FX (`spawn_move_fx`), advance the three effect
    /// scene-graphs ([`Self::tick_effect_scene_graphs`]), route the battle
    /// effect-script spawns ([`Self::route_battle_effect_spawns`]) and drain
    /// the ANIMATE cues ([`Self::drain_field_anim_cues`]).
    ///
    /// Each of those has a world side a script or the battle action state
    /// machine waits on - a routed effect is only retired by the scene-graph
    /// tick, a latched `+0x5E` clip is what the NPC motion reads - so a driver
    /// that ticks the scene without this tail measures a different game from
    /// the one the play hosts run. `engine-shell`'s `BootSession::tick` calls
    /// it for every headless driver; the play hosts interleave their render
    /// work between the same steps and call the steps themselves.
    ///
    /// The summon-spawn request (`World::take_pending_summon_spawn`) is not
    /// taken here: its only consumer is a host seating the namesake creature's
    /// mesh, a render duty with no world side, and a headless caller that
    /// observes the request reads it off the world after the tick.
    pub fn step_world_frame_tail(
        &mut self,
        scene_bundle: Option<&PlayerAnmBundle>,
        locomotion_bundle: Option<&PlayerAnmBundle>,
        npc_bundle: impl Fn(u8) -> Option<bool>,
    ) -> WorldFrameTail {
        let mut move_fx_cue = None;
        if let Some((move_id, origin)) = self.take_pending_move_fx_spawn()
            && self.spawn_move_fx(move_id, origin)
        {
            move_fx_cue = self.take_pending_move_fx_cue();
        }
        self.tick_effect_scene_graphs();
        let routed_effect_spawns = self.route_battle_effect_spawns();
        let npc_retargets = self.run_field_npc_clips(scene_bundle, locomotion_bundle, npc_bundle);
        WorldFrameTail {
            move_fx_cue,
            routed_effect_spawns,
            npc_retargets,
        }
    }

    /// Advance the three move-VM effect scene-graphs one tick: the active
    /// Seru-magic summon, the battle move-FX, and the field op-`0x34` sub-3
    /// effects. Each self-gates to a no-op when nothing is live.
    pub fn tick_effect_scene_graphs(&mut self) {
        // An effect the install slice staged inside a held load takes its
        // first step with the field's first frame.
        if self.field_vm.load_slice_queues.is_some() {
            return;
        }
        self.tick_summon(EFFECT_SCENE_GRAPH_STEP);
        self.tick_move_fx(EFFECT_SCENE_GRAPH_STEP);
        self.tick_field_fx(EFFECT_SCENE_GRAPH_STEP);
    }

    /// Drain every scripted VRAM effect into the scene VRAM: the op-`0x43`
    /// `MoveImage` stamps, the op-`0x43` sub-`0x12` rect copies, the ambient
    /// move-VM effect tree, and the CLUT-cell one-shots and blend fades.
    /// Returns `true` when any VRAM word changed (the host re-uploads).
    ///
    /// Every step runs every tick, empty or not: each one drains its own tick
    /// backlog and self-gates, so skipping them while their lists are empty
    /// is not free - it banks ticks a later effect then consumes at once.
    ///
    /// `back_buffer` is forwarded to [`World::apply_vram_rect_copies`]; both
    /// hosts present one framebuffer page and pass `false`.
    ///
    /// Off in battle, where the host's VRAM image is the battle one and a
    /// field write would clobber it.
    pub fn step_field_vram_effects(&mut self, vram: &mut psx_tim::Vram, back_buffer: bool) -> bool {
        if self.mode == SceneMode::Battle {
            return false;
        }
        // The dance hall's tree writes the hall's VRAM, not the walked-in
        // scene's (`World::step_dance_ambient`).
        if self.ambient.venue_restore.is_some() {
            return false;
        }
        let reloaded = self.reload_field_tims(vram);
        let moved = self.apply_script_vram_moves(vram);
        let copied = self.apply_vram_rect_copies(vram, back_buffer);
        // A film's strips stand where its state held them, ahead of the
        // rotates this pass owes.
        let strips = std::mem::take(&mut self.ambient.strip_seed);
        for ((x, y, w, _), texels) in &strips {
            crate::world::ambient::write_rect(vram, *x, *y, *w, texels);
        }
        let landed = !strips.is_empty();
        let ambient = self.step_ambient_fx(vram);
        let clut = self.step_clut_fx(vram);
        let seeded = self.apply_vram_rect_seed(vram);
        // A pack map's animated materials (no-op off a map).
        let materials = self.step_expansion_materials(vram);
        // A seated Grid Duel's card page (no-op without one).
        let duel = self.step_duel_card_page(vram);
        reloaded | moved | copied | landed | ambient | clut | seeded | materials | duel
    }

    /// Whether the field-NPC clip players advance this tick: only while the
    /// field owns the frame. Field actors are not ticked under a battle, a
    /// minigame or a movie - the field overlay that steps them is not the one
    /// running - so an NPC walks back into the field on the clip frame it
    /// left. The native window already held its players still off the field
    /// while the page ran them in every mode, so an NPC came back from a
    /// fight on a different frame per host.
    ///
    /// The **overworld** is the field: a kingdom map is an ordinary
    /// `game_mode 0x03` field-run scene whose frame pump is the town's
    /// (`docs/subsystems/world-map.md`), and its MAN-placed actors play the
    /// kingdom bundle's slot-4 clips through the same per-actor tick
    /// `FUN_800204F8` (a live `map01` actor list resolves four clip-bound
    /// actors into that bank, `docs/formats/world-map-overlay.md`). The
    /// port's separate [`SceneMode::WorldMap`] is the camera / encounter
    /// controller, not a different actor frame, so the clips run there too.
    pub fn field_npc_clips_advance(&self) -> bool {
        // An in-world golf round or race keeps the field's NPCs - its
        // bodies among them - animating under the mode seat.
        matches!(self.mode, SceneMode::Field | SceneMode::WorldMap)
            || self.pack_mode_stage().is_some()
    }

    /// Drain this tick's ANIMATE cues, in every scene mode.
    ///
    /// The **player** half is applied here: a settle pick that binds from the
    /// scene bank resolves against `scene_bundle`, and each `A2 F8 <move_id>`
    /// ExecMove poke above the two locomotion moves queues scene record
    /// `move_id - 1` as a scripted one-shot over the idle / walk pair. The
    /// queue is emptied whether or not a bundle is present, as retail's poke
    /// is consumed whether or not it binds.
    ///
    /// The **NPC** half (op `0x4B`, a cross-context ExecMove, a `4C 51` run's
    /// move id) is resolved and handed back: `npc_bundle(slot)` answers
    /// whether the host animates that slot and, if so, which bundle it spawned
    /// posing from - the party locomotion bundle (`Some(true)`) or the scene's
    /// own (`Some(false)`). A cue's anim id names record `id - 1` of the bank
    /// the actor's **live** party-bank bit selects
    /// ([`Self::npc_party_bank`]), as `FUN_800204F8` binds it - the host's
    /// spawn answer stands in only for a slot no channel carries. A party
    /// member's story beats drop that bit to play a scene-bank gesture and
    /// raise it again after, so binding by spawn class played the gesture's
    /// id out of the locomotion bundle: the wrong clip, no clip, or a
    /// two-bone save-crystal record on a ten-bone body.
    ///
    /// The binder compares no counts, so a slot with a seated node takes any
    /// clip and [`Self::npc_clip_fits_node`] leaves the body undrawn while
    /// the counts differ. A slot with no seated node (a party model, whose
    /// table has more objects than the clips pose) refuses a clip of another
    /// count than its first: the hosts cut its mesh to that count.
    pub fn drain_field_anim_cues(
        &mut self,
        scene_bundle: Option<&PlayerAnmBundle>,
        locomotion_bundle: Option<&PlayerAnmBundle>,
        npc_bundle: impl Fn(u8) -> Option<bool>,
    ) -> Vec<NpcClipRetarget> {
        if let (Some(bundle), Some(anim)) = (scene_bundle, self.locomotion.player_anim.as_mut()) {
            anim.resolve_scene_clip(bundle);
        }
        let moves = std::mem::take(&mut self.locomotion.player_move_cues);
        let word = self.locomotion.player_poke_word.take();
        let mut poked = None;
        if let Some(bundle) = scene_bundle {
            for id in moves {
                if let Some(anim) = self.locomotion.player_anim.as_mut()
                    && let Some(record) = usize::from(id).checked_sub(1)
                    && let Some(clip) = FieldClipPlayer::from_record(bundle, record)
                        .filter(|c| c.bone_count() == anim.idle.bone_count())
                {
                    anim.bind_scripted(u16::from(id) - 1, clip);
                    poked = Some(u16::from(id) - 1);
                }
            }
        }
        // The poke binds and steps in the op: `A2 F8 <id>` writes `+0x5C`
        // and calls the consumer `FUN_800204F8`, which re-points the clip,
        // zeroes the cursor and steps it before the frame's draw. The
        // player's own clip tick ran earlier in the frame (its node leads
        // the actor-list walk), so the poked clip takes the frame's step
        // here: a PCSX-Redux film of the town01 opening binds record 47 at
        // cursor `8` on the frame record 46 latches its end (vsync `1558`).
        // A seat (`4C 51` on the player) binds through the same consumer
        // call, so any scene pick a script made after the tick binds here.
        let grid = self.clock.script_frame_delta();
        if grid > 0
            && let Some(anim) = self.locomotion.player_anim.as_mut()
        {
            if let Some(record) = poked {
                anim.select_scene_record(Some(record));
            }
            if poked.is_some() || anim.script_pick_due() {
                match word.filter(|_| poked.is_some()) {
                    Some((word, rate)) => self.step_player_poked_scene_clip(grid, word, rate),
                    None => self.tick_field_player_anim_scaled(grid),
                }
            }
        }
        // A tick that held for a scene pick whose clip resolves here owes the
        // frame's step (`FieldPlayerAnim::bind_step_due`).
        if self
            .locomotion
            .player_anim
            .as_ref()
            .is_some_and(|a| a.bind_step_due())
        {
            self.tick_field_player_anim_scaled(0);
        }
        if let Some(draw) = self.locomotion.player_phase_draw.take() {
            self.seat_player_clip_phase(draw);
        }
        let drained = std::mem::take(&mut self.npcs.anim_cues);
        let poked = std::mem::take(&mut self.npcs.poked_cues);
        let poke_flags = std::mem::take(&mut self.npcs.poke_flags);
        let mut cues: Vec<(u8, u8)> = Vec::with_capacity(drained.len());
        for (slot, (count, base_id, frames)) in drained {
            // A move write releases a clip a model re-stage froze.
            self.npcs.clip_held.remove(&slot);
            // Retail's `+0x5E` latch: a single-move cue is a `+0x5C` write,
            // and the consumer latches it as the playing move; a sequence
            // cue is not one move, so nothing is latched for the slot.
            if count == 1 && frames.is_empty() {
                self.npcs.clip_current.insert(slot, base_id);
            } else {
                self.npcs.clip_current.remove(&slot);
            }
            cues.push((slot, base_id));
        }
        // The cue map is a hash map; apply in slot order so both hosts see
        // the same sequence.
        cues.sort_unstable();
        cues.into_iter()
            .filter_map(|(slot, base_id)| {
                let spawn_party = npc_bundle(slot)?;
                let bundle = if self.npc_clip_party_bank(slot, spawn_party) {
                    locomotion_bundle
                } else {
                    scene_bundle
                }?;
                let record = (base_id as usize).checked_sub(1)?;
                FieldClipPlayer::from_record(bundle, record)
                    .filter(|p| self.npc_clip_binds(slot, p))
                    .map(|player| (slot, base_id, NpcClipRetarget { slot, player }))
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|(slot, base_id, r)| {
                let was = self
                    .npcs
                    .clip_cursors
                    .get(&slot)
                    .map(|c| (c.anim_id, c.frames));
                // A poke's own step is taken below when a frame ran.
                if poked.contains(&slot)
                    && self.clock.script_frame_delta() > 0
                    && self.field_npc_clips_advance()
                {
                    self.npcs.prologue_steps.remove(&slot);
                }
                self.bind_npc_clip_cursor(slot, base_id, &r.player);
                let now = self
                    .npcs
                    .clip_cursors
                    .get(&slot)
                    .map(|c| (c.anim_id, c.frames));
                // The re-target binds and steps in one consumer call
                // (`FUN_800204F8`, which the field-actor driver runs after
                // the actor's stream on the same frame), before the draw: the
                // frame's anim tick already ran on the old clip, so the new
                // one takes this frame's step here. A PCSX-Redux walk film of
                // `town01_npc16_dialogue_first_page` draws each villager's
                // stand / walk switch from cursor `8` on its bind frame.
                //
                // A script's poke (`22` / `A2`, the `4C 51` seat) binds and
                // steps through the op's own consumer call, and the actor's
                // tick steps the clip again later in the same walk: the
                // record contexts tick on list 0, ahead of the placements
                // (list 2). So a poked clip the hosts bind here takes both
                // steps. A walk film of `vozz_ozma_hatching_hover` reads
                // cursor `16`, two of the clip's `8` a pass, on the pass
                // `P2[17]`'s `CC 07 51 7B 64 80 10` seats flat `7` on party
                // clip `16`.
                //
                // The poke's step runs under the control word the op saw
                // (`AC` / `AB` ops after the `A2` land before the drain):
                // `taiku` `P2[24]` binds flat 60's clip `9` under the hold
                // bit (`A2 3C 09`, then `AC 3C 07`), and the retail film
                // reads cursor `8` on the poke frame, the frame tick's step
                // alone.
                let grid = self.clock.script_frame_delta();
                let mut at_op = 0;
                let r_step = r.player.step();
                if was != now && grid > 0 && self.field_npc_clips_advance() {
                    if poked.contains(&slot) {
                        match poke_flags.get(&slot) {
                            Some(&(f, r)) => {
                                // A rate word no op has written is the
                                // clip's own step, or the template's rate
                                // where the clip's divisor is applied live.
                                let own = if self.npcs.clip_rate_live.contains(&slot) {
                                    legaia_engine_field::field_anim::CLIP_RATE as i16
                                } else {
                                    i16::try_from(r_step).unwrap_or(i16::MAX)
                                };
                                let r = if r > 0 { r } else { own };
                                self.tick_npc_clip_slot_under(slot, grid, f, r)
                            }
                            None => self.tick_npc_clip_slot(slot, grid),
                        }
                    }
                    at_op = self
                        .npcs
                        .clip_cursors
                        .get(&slot)
                        .map_or(0, |c| c.cursor.max(0) as u32);
                    self.tick_npc_clip_slot(slot, grid);
                }
                if self.field_vm.clones_seen {
                    self.pose_clones_awaiting(slot, at_op, &r.player);
                }
                r
            })
            .collect()
    }

    /// Seat the object count of placement `slot`'s model as its render node's
    /// (`FUN_80024D78`: `count = *(tmd + 8)`). Hosts call it beside the spawn
    /// clip's bind, for a scene-pool model.
    ///
    /// REF: FUN_80024D78
    pub fn seat_npc_node_objects(&mut self, slot: u8, objects: usize) {
        self.npcs.node_objects.insert(slot, objects);
        self.npcs.clip_bones.insert(slot, objects);
    }

    /// Whether `player`'s clip binds to `slot`
    /// ([`Self::drain_field_anim_cues`]).
    pub(crate) fn npc_clip_binds(&self, slot: u8, player: &FieldClipPlayer) -> bool {
        self.npcs.node_objects.contains_key(&slot)
            || self
                .npcs
                .clip_bones
                .get(&slot)
                .is_none_or(|&b| player.bone_count() == b)
    }

    /// Whether the clip `slot` plays has as many bones as its node has
    /// objects. The animated renderer compares the two before it poses
    /// anything and skips the whole body when they differ
    /// (`bne v1,a0,0x8001bdcc` at `0x8001BAF0`).
    ///
    /// REF: FUN_8001B964
    pub fn npc_clip_fits_node(&self, slot: u8) -> bool {
        // Draw kind `5` never reaches the animated renderer.
        if self.field_npc_static_arm(slot) {
            return true;
        }
        match (
            self.npcs.node_objects.get(&slot),
            self.npcs.clip_players.get(&slot),
        ) {
            (Some(&n), Some(p)) => p.bone_count() == n,
            _ => true,
        }
    }

    /// Bind NPC `slot`'s world-owned clip cursor to `player`'s clip (anim id
    /// `anim_id`) - the binder half of `FUN_800204F8`: the cursor restarts at
    /// frame 0 and the actor's `+0x62` word is left alone, and re-binding the
    /// id already playing is a no-op (`+0x5C == +0x5E`). Hosts call this when
    /// they build a slot's clip player at scene entry;
    /// [`Self::drain_field_anim_cues`] calls it for every re-target.
    ///
    /// PORT: FUN_800204F8 (binder half)
    pub fn bind_npc_clip_cursor(&mut self, slot: u8, anim_id: u8, player: &FieldClipPlayer) {
        self.npcs
            .clip_bones
            .entry(slot)
            .or_insert_with(|| player.bone_count());
        let frames = u16::try_from(player.frame_count())
            .unwrap_or(u16::MAX)
            .max(1);
        let rate = i16::try_from(player.step()).unwrap_or(i16::MAX).max(1);
        if let Some(c) = self.npcs.clip_cursors.get_mut(&slot)
            && c.anim_id == anim_id
            && c.frames == frames
        {
            self.seat_npc_phase_draw(slot);
            return;
        }
        // The step is the player's own (`clip_step` of the record header);
        // the ungated arm of the tick's step select passes it through as-is.
        let mut cursor = PropAnim::cross_context(anim_id.max(1), frames);
        cursor.rate = rate;
        if let Some(flags) = self.npc_channel_local_flags(slot) {
            cursor.flags = flags;
        }
        // A party-bank record is not in the scene's clip table, so its gate
        // and divisor come with the player: the advance reads `+0x6A` for
        // either bank (`0x800205C8`, `0x800205EC`). `deroa` `P2[9]` halves
        // flat `21`'s rate (`CC 15 41 08`) for party clip `18`. The gate is
        // kept at the template rate too, for a record that slows the actor
        // with the clip already playing: `bubu1` `P2[0]` seats Noa in clip
        // `10` with `CC 4F 51 .. 0A` and walks her on `CC 4F 41 08`.
        let live = self.npc_party_bank(slot) == Some(true);
        if live {
            (cursor.scaled_step, cursor.step_div) = player.step_gate();
            cursor.rate = self
                .npc_channel_clip_rate(slot)
                .unwrap_or(legaia_engine_field::field_anim::CLIP_RATE as i16);
        }
        // A prologue's op stepped the clip as it bound it, before the scene's
        // first pass steps it again. A later op's word waits for that pass: a
        // chest's `22 17` steps its lid and the `4C 35` behind it puts it back
        // shut. A phase the prologue draws behind the seat replaces the step.
        if let Some(seat) = self.npcs.prologue_steps.remove(&slot)
            && seat.clip == anim_id
        {
            let mut stepped = cursor;
            stepped.flags = seat.flags;
            if live && seat.rate > 0 {
                stepped.rate = seat.rate;
            }
            stepped.tick_scaled(seat.step);
            cursor.cursor = stepped.cursor;
        }
        self.npcs.clip_cursors.insert(slot, cursor);
        if live {
            self.npcs.clip_rate_live.insert(slot);
        } else {
            self.npcs.clip_rate_live.remove(&slot);
        }
        self.seat_npc_phase_draw(slot);
    }

    /// Op `4C C0` on NPC `slot` (arm `0x801E260C`): when the actor has a
    /// move (`+0x5C > 0`), draw one `rand()` and seat the clip cursor at
    /// `(rand() % frames) << 4` (`0x801E2624..0x801E2670`). Retail binds the
    /// clip a preceding `4C 51` / `A2` named inside the same op
    /// (`FUN_800204F8`); here that clip is still a queued cue until the
    /// hosts drain it, so the draw waits in [`FieldNpcState::phase_draws`]
    /// for the bind that lands it. `false` when no move is active (retail
    /// draws nothing then).
    ///
    /// PORT: FUN_801DE840 (`4C C0`, the clip-phase randomiser)
    pub(crate) fn randomize_npc_clip_phase(&mut self, slot: u8) -> bool {
        let pending = self.npcs.anim_cues.get(&slot).map(|&(_, id, _)| id);
        if pending.is_none() && self.npcs.clip_held.contains(&slot) {
            return false;
        }
        let move_id = pending
            .or_else(|| self.npcs.clip_current.get(&slot).copied())
            .or_else(|| self.npcs.clip_cursors.get(&slot).map(|c| c.anim_id));
        if move_id.is_none_or(|id| id == 0) {
            return false;
        }
        let draw = self.next_rand();
        let clip = move_id.unwrap_or(0);
        self.npcs.phase_draws.insert(slot, (draw, clip));
        let bound = self
            .npcs
            .clip_cursors
            .get(&slot)
            .is_some_and(|c| pending.is_none_or(|id| c.anim_id == id));
        if bound {
            self.seat_npc_phase_draw(slot);
        }
        true
    }

    /// [`Self::randomize_npc_clip_phase`] on the player: `town0d` `P2[32]`
    /// seats him on scene clip `11` and then runs `CC F8 C0`. A scene clip
    /// binds in the frame tail, so its phase waits for it there.
    ///
    /// PORT: FUN_801DE840 (`4C C0`, the clip-phase randomiser)
    pub(crate) fn randomize_player_clip_phase(&mut self) -> bool {
        if self.locomotion.player_clip <= 0 {
            return false;
        }
        let draw = self.next_rand();
        if self.locomotion.player_move_cues.is_empty()
            && !self
                .locomotion
                .player_anim
                .as_ref()
                .is_some_and(|a| a.scene_pick_unbound())
        {
            self.seat_player_clip_phase(draw);
        } else {
            self.locomotion.player_phase_draw = Some(draw);
        }
        true
    }

    /// Seat the clip the player plays at `(draw % frames) << 4`.
    fn seat_player_clip_phase(&mut self, draw: u32) {
        let pose = self
            .locomotion
            .player_anim
            .as_mut()
            .map(|a| a.seat_phase(draw));
        if let Some(pose) = pose
            && let Some(actor) = self
                .player_actor_slot
                .and_then(|s| self.actors.get_mut(usize::from(s)))
        {
            actor.pose_frame = Some(pose);
        }
    }

    /// The placement spawner's clip-phase draw (`FUN_8003A1E4`,
    /// `0x8003A404..0x8003A454`): a placement whose header names a move
    /// (`+0x5C > 0`, `anim`) binds the clip (`FUN_800204F8`), draws one
    /// `rand()` and seats its cursor at `(rand() % frames) << 4`. The clip is
    /// not bound here yet, so the draw waits in [`FieldNpcState::phase_draws`]
    /// for the host's bind of that clip, the same hand-off as op `4C C0`.
    ///
    /// PORT: FUN_8003A1E4 (`0x8003A410`, the spawn-time clip phase)
    pub(crate) fn draw_placement_spawn_phase(&mut self, slot: u8, anim: u8) {
        let draw = self.next_rand();
        self.npcs.phase_draws.insert(slot, (draw, anim));
    }

    /// The clip step a spawn prologue's `4C 51` or `22` takes on the clip it
    /// names.
    ///
    /// The op calls the clip consumer itself (`jal 0x800204F8` at
    /// `0x801E1A98` / `0x801DEAB4`), which binds and then steps under the control word
    /// standing at the op, at the frame step the init runs on: the departing
    /// scene's, since only the pacer writes `DAT_1F800393`. So a villager
    /// stands one step into his idle while the scene still loads, and the
    /// first field pass takes the second. The hosts bind the clip after the
    /// pre-run, so the step waits here for [`Self::bind_npc_clip_cursor`].
    ///
    /// REF: FUN_800204F8, FUN_801DE840 (`0x801E1A90..0x801E1A9C`, `0x801DEAA8..0x801DEAB4`)
    pub(crate) fn note_prologue_seat_step(&mut self, slot: u8, clip: u8, flags: u16, rate: i16) {
        let playing = self.npcs.clip_cursors.get(&slot).map(|c| c.anim_id);
        if clip == 0 || playing == Some(clip) || !self.clock.game_tick_live {
            self.npcs.prologue_steps.remove(&slot);
            return;
        }
        self.npcs.prologue_steps.insert(
            slot,
            crate::world::field_npc_state::PrologueSeatStep {
                clip,
                flags,
                rate,
                step: u16::from(self.clock.frame_step.max(1)),
            },
        );
    }

    /// A `4C D2` re-seat's header clip on a placement whose cursor is still
    /// bound: the new allocation's `+0x5E = -1` (`FUN_80020DE0`, `0x80020E9C`)
    /// makes the spawner's bind restart the header clip at frame `0` and the
    /// draw just taken seats its phase (`0x8003A404..0x8003A454`). A cursor on
    /// another clip is left to the next bind, which spends the draw.
    ///
    /// REF: FUN_8003A1E4, FUN_80020DE0
    pub(crate) fn restart_respawned_header_clip(&mut self, slot: u8, anim: u8) {
        let Some(c) = self.npcs.clip_cursors.get_mut(&slot) else {
            return;
        };
        if c.anim_id != anim {
            return;
        }
        c.cursor = 0;
        self.seat_npc_phase_draw(slot);
    }

    /// Seat a waiting clip-phase draw on NPC `slot`'s bound cursor, when the
    /// cursor plays the clip the draw was taken for. A cursor bound to another
    /// clip consumes the draw unseated: retail seated it on the old clip, and
    /// `FUN_800204F8`'s restart of the new one zeroed `+0x68`
    /// (`sh zero,0x68(s0)` at `0x8002059C`).
    fn seat_npc_phase_draw(&mut self, slot: u8) {
        let Some(c) = self.npcs.clip_cursors.get_mut(&slot) else {
            return;
        };
        let Some((draw, clip)) = self.npcs.phase_draws.remove(&slot) else {
            return;
        };
        if c.anim_id != clip {
            return;
        }
        let frames = u32::from(c.frames.max(1));
        c.cursor = ((draw % frames) << 4) as i16;
    }

    /// The forced clip restart of ops `0x22` / `A2` ExecMove and `4C 51` on
    /// NPC `slot`. Both arms store `-2` into the playing-clip word `+0x5E`
    /// before they write the move into `+0x5C` and call the consumer (`22`:
    /// `sh v0,0x5e(s5)` at `0x801DEAAC`, `jal 0x800204F8` at `0x801DEAB4`;
    /// `4C 51`: `0x801E1A90..0x801E1A9C`), so the consumer's change test
    /// (`0x80020570..0x8002057C`) always fails and the clip restarts at
    /// `+0x68 = 0` - the move already playing included. Only the ambient
    /// motion VM's requests go through the change test unforced.
    ///
    /// So the op drops any waiting phase draw (the spawner's, seated on the
    /// header clip before a prologue's poke ran, is zeroed by it), and a
    /// cursor already on `move_id` goes back to its start: one the world can
    /// re-bind from the scene's record table is dropped for
    /// [`Self::bind_npc_scene_clip`] to bind afresh when the caller binds next
    /// (`rebind`), any other restarts in place, stepped once as a fresh bind
    /// is: a host-held one (party bank), and the install pre-run's, which
    /// leaves the bind to the hosts. A town's
    /// villagers, each poked by its prologue, so start their idles together,
    /// as retail's do, and a record that re-plays the gesture it is already
    /// in waits out the whole clip on its end latch.
    ///
    /// PORT: FUN_801DE840 (`0x801DEAA8..0x801DEAB4`, `0x801E1A90..0x801E1A9C`)
    pub(crate) fn restart_npc_clip(
        &mut self,
        slot: u8,
        move_id: u8,
        party_bank: bool,
        rebind: bool,
    ) {
        // Move `0` binds nothing (`blez` at `0x8002052C`): the cursor, and
        // the spawner's phase draw waiting for the hosts' bind, stand.
        if move_id == 0 {
            return;
        }
        self.npcs.phase_draws.remove(&slot);
        let Some(c) = self.npcs.clip_cursors.get_mut(&slot) else {
            return;
        };
        if c.anim_id != move_id {
            return;
        }
        let rebinds = rebind
            && !party_bank
            && self
                .locomotion
                .scene_clip_meta
                .get(usize::from(move_id) - 1)
                .is_some_and(|&(frames, _, _)| frames != 0);
        if rebinds {
            self.npcs.clip_cursors.remove(&slot);
        } else {
            c.cursor = 0;
            if self.clock.game_tick_live {
                c.tick_scaled(u16::from(self.clock.frame_step.max(1)));
                if let Some(owed) = self.npcs.owed_frame_ticks.as_mut() {
                    owed.insert(slot);
                }
            }
        }
    }

    /// Bind NPC `slot`'s world-owned clip cursor to scene-bank clip `anim_id`
    /// at the moment a script pokes it (op `0x22`, `A2 <id> <clip>` or the
    /// actor's own `22 <clip>`), from the scene bundle's own record metadata.
    ///
    /// Retail binds inside the poke: `FUN_80024E08` writes `+0x5C` and the
    /// actor's next clip tick re-points `+0x4C` and zeroes `+0x68`, so a
    /// record that pokes a clip and then spins on its end latch
    /// (`AC <id> 08` / `AD <id> 08`) waits the clip's own length whichever
    /// host is drawing. The hosts' own bind
    /// ([`Self::bind_npc_clip_cursor`], from the clip player they build)
    /// lands on the same id and frame count, and so is a no-op after this one.
    ///
    /// The cursor keeps the record's gate and divisor and steps at the
    /// actor's own rate `rate` (`+0x6A`, which op `4C 41` rewrites - the
    /// template's `8` unless a script slowed it), re-read each tick by
    /// [`Self::tick_npc_clips`]. A party-bank actor (`party_bank`) is left to
    /// the host: its clip lengths live in the locomotion bundle, which the
    /// world does not hold.
    ///
    /// A new clip takes two of its steps on the frame of the poke: a
    /// per-vsync capture of `opdeene` `P2[18]` (`autorun_opdeene_pacing.lua`)
    /// reads flat 5's cursor at `2 * step * frame step` (`48`, `24`, and
    /// `224 - 48` reversed) on the first frame after each `A2 05 <clip>`, and one
    /// step a frame from there. So the bind ticks the new cursor once at the
    /// frame step, ahead of the frame's own anim tick, and returns the
    /// control word that tick left (a consumed restart request `0x200`) for
    /// the caller to write back over the actor's `+0x62`. `None` when no
    /// cursor was bound. Only while the game-tick clock runs; without it a
    /// tick is a frame and the bind keeps its cursor at the clip's start.
    ///
    /// PORT: FUN_800204F8 (binder half, at the poke)
    pub fn bind_npc_scene_clip(
        &mut self,
        slot: u8,
        anim_id: u8,
        party_bank: bool,
        flags: u16,
        rate: i16,
    ) -> Option<u16> {
        if anim_id != 0 {
            self.npcs.clip_held.remove(&slot);
        }
        if party_bank || anim_id == 0 {
            return None;
        }
        let &(frames, gated, div) = self
            .locomotion
            .scene_clip_meta
            .get(usize::from(anim_id) - 1)?;
        if frames == 0 {
            return None;
        }
        if let Some(c) = self.npcs.clip_cursors.get(&slot)
            && c.anim_id == anim_id
        {
            self.seat_npc_phase_draw(slot);
            return None;
        }
        let mut cursor = PropAnim::cross_context(anim_id, frames);
        cursor.scaled_step = gated;
        cursor.step_div = div;
        if rate > 0 {
            cursor.rate = rate;
        }
        cursor.flags = flags;
        if self.clock.game_tick_live {
            cursor.tick_scaled(u16::from(self.clock.frame_step.max(1)));
            if let Some(owed) = self.npcs.owed_frame_ticks.as_mut() {
                owed.insert(slot);
            }
        }
        let out = cursor.flags;
        self.npcs.clip_cursors.insert(slot, cursor);
        self.npcs.clip_rate_live.insert(slot);
        self.seat_npc_phase_draw(slot);
        Some(out)
    }

    /// Whether NPC `slot`'s actor carries the party-bank bit `0x01000000` -
    /// the bit `FUN_800204F8` routes its clip ids through the party
    /// locomotion bank on - read off its placement channel's live flag word.
    /// `None` when no placement channel carries the slot.
    ///
    /// REF: FUN_800204F8 (`0x8002053C`), FUN_8003A1E4 (the spawn seed)
    pub fn npc_party_bank(&self, slot: u8) -> Option<bool> {
        self.channel_view()
            .iter()
            .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
            .map(|c| c.ctx.flags & legaia_engine_field::field_player_clip::PARTY_BANK_FLAG != 0)
    }

    /// Whether NPC `slot`'s clip ids name records of the party locomotion
    /// bank (`true`) or of the scene's own bank (`false`): the live
    /// party-bank bit ([`Self::npc_party_bank`]), and the spawn class
    /// (`spawn_party`, a global-pool party model) only for a slot no
    /// placement channel carries.
    ///
    /// Both the clip a host binds when it uploads the scene's NPCs and every
    /// later re-target resolve through this. The spawn binding used to pick
    /// by spawn class alone, so a party model whose spawn prologue had
    /// already dropped the bit for a scene-bank gesture (`B2 <id> 18`, then
    /// `A2 <id> <move>`) bound the id out of the locomotion bank - a different
    /// record, or none when the locomotion bank is shorter than the id.
    ///
    /// REF: FUN_800204F8 (`0x8002053C`)
    pub fn npc_clip_party_bank(&self, slot: u8, spawn_party: bool) -> bool {
        self.npc_party_bank(slot).unwrap_or(spawn_party)
    }

    /// The `+0x62` anim-control word of NPC `slot`'s spawned context, if a
    /// placement channel carries it.
    fn npc_channel_local_flags(&self, slot: u8) -> Option<u16> {
        self.field_vm
            .channels
            .iter()
            .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
            .map(|c| c.ctx.local_flags)
    }

    /// The clip rate `+0x6A` of NPC `slot`'s spawned context, when a
    /// placement channel carries it and the word is live (non-zero).
    fn npc_channel_clip_rate(&self, slot: u8) -> Option<i16> {
        self.field_vm
            .channels
            .iter()
            .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
            .map(|c| c.ctx.field_6a)
            .filter(|&r| r > 0)
    }

    /// One field frame of the per-actor anim tick over every bound NPC clip
    /// cursor: the slot's channel `+0x62` goes in, the tick consumes a restart
    /// request, steps unless held, wraps or clamps, latches the end bit, and
    /// the word goes back to the channel - where the actor's own script (or a
    /// talk running on it) reads the latch. An actor whose word is the
    /// template's looping state plays exactly as a free-running clip.
    ///
    /// REF: FUN_800204F8
    pub fn tick_npc_clips(&mut self) {
        self.tick_npc_clips_scaled(1);
    }

    /// [`Self::tick_npc_clips`] for a game frame `scale` vsyncs long
    /// ([`legaia_engine_scene::field_env::PropAnim::tick_scaled`]).
    ///
    /// PORT: FUN_800204F8 (advance half, NPC actors)
    pub fn tick_npc_clips_scaled(&mut self, scale: u16) {
        if !self.field_npc_clips_advance() {
            return;
        }
        let slots: Vec<u8> = self.npcs.clip_cursors.keys().copied().collect();
        for slot in slots {
            self.tick_npc_clip_slot(slot, scale);
        }
    }

    /// One anim tick of NPC `slot`'s clip cursor ([`Self::tick_npc_clips_scaled`]).
    /// [`Self::tick_npc_clip_slot`] under the control word `flags` and the
    /// rate `rate` in place of the channel's live ones, which neither the
    /// cursor nor the channel keeps: the step a poke's own consumer call took
    /// before the record's later ops changed them. `rugi` `P2[72]` binds
    /// flat 13's clip `9` at rate `8` (`A2 0D 09`) and quadruples the rate
    /// four ops on (`CC 0D 41 40`): retail's cursor reads `80` on the frame,
    /// `16` of it the poke's.
    fn tick_npc_clip_slot_under(&mut self, slot: u8, scale: u16, flags: u16, rate: i16) {
        if self.npcs.clip_held.contains(&slot) {
            return;
        }
        self.adopt_live_clip_rate(slot);
        let live_rate = self.npcs.clip_rate_live.contains(&slot) && rate > 0;
        let Some(c) = self.npcs.clip_cursors.get_mut(&slot) else {
            return;
        };
        let keep = (c.flags, c.rate);
        c.flags = flags;
        if live_rate {
            c.rate = rate;
        }
        c.tick_scaled(scale);
        (c.flags, c.rate) = keep;
    }

    /// A model re-stage (`FUN_80024E08`) on NPC `slot`: `+0x5C = 0`, so the
    /// clip consumer steps nothing until a script writes the next move
    /// ([`FieldNpcState::clip_held`]). The actor's clip consumer runs after
    /// the record contexts and after its own stream, so a step this frame's
    /// anim tick already took is taken back: `uru` `P2[35]` re-models its
    /// eight bodies (`CC 1C..23 50 4B 00`) at vsync `1377` and the retail
    /// film holds each body's cursor where the frame before left it (flat
    /// `33` at `608`) until `P2[35]` binds a clip again.
    ///
    /// PORT: FUN_800204F8 (`blez a0,0x80020730` at `0x8002052C`)
    pub fn hold_npc_clip(&mut self, slot: u8) {
        self.npcs.clip_held.insert(slot);
        if let Some(&(frame, before)) = self.npcs.clip_tick_undo.get(&slot)
            && frame == self.frame
            && let Some(c) = self.npcs.clip_cursors.get_mut(&slot)
        {
            *c = before;
        }
    }

    /// Whether NPC `slot`'s end latch (`+0x62 & 0x100`) rose on its last anim
    /// tick, this game frame's, out of sight of the context `caller`: list
    /// `2` is walked in link order, placements as they were seated with a
    /// respawned one at the tail, which is the order of the channel set. A
    /// caller linked ahead of `slot` has run its slice by the time the tick
    /// raises the bit, and reads it a game frame later: the Genesis Tree's
    /// talk (`vozz` `P1[7]`, flat `11`) waits on flat `6`, which the scene
    /// respawned behind it; the latch is up on vsync `89` and the talk goes
    /// on at `91`.
    ///
    /// REF: FUN_8002519C, FUN_800204F8 (0x800206E4..0x8002072C)
    pub(crate) fn npc_clip_latch_behind(&self, caller: u8, slot: u8) -> bool {
        use legaia_engine_vm::actor_tick::CLIP_END;
        self.placement_linked_behind(caller, slot)
            && self
                .npcs
                .clip_tick_undo
                .get(&slot)
                .zip(self.npcs.clip_cursors.get(&slot))
                .is_some_and(|((_, before), now)| {
                    before.flags & CLIP_END == 0 && now.flags & CLIP_END != 0
                })
    }

    /// Whether placement `slot` is linked behind placement `caller` on actor
    /// list `2`.
    fn placement_linked_behind(&self, caller: u8, slot: u8) -> bool {
        let at = |s: u8| {
            self.field_vm
                .channels
                .iter()
                .position(|c| !c.object_bind && c.placement_index == usize::from(s))
        };
        matches!((at(caller), at(slot)), (Some(a), Some(b)) if a < b)
    }

    /// The frame's anim tick of every clip in `owed` a talk's slice bound on
    /// a placement linked behind the talker: the walk reaches it after the
    /// slice. The Genesis Tree's talk (`vozz` `P1[7]`) binds clip `10` on
    /// flat `6` behind it, and retail's cursor reads `32`, two steps, on the
    /// frame of the poke.
    ///
    /// REF: FUN_8002519C, FUN_800204F8
    pub(crate) fn tick_owed_clips_behind(
        &mut self,
        talker: Option<u8>,
        owed: std::collections::BTreeSet<u8>,
    ) {
        let grid = self.clock.script_frame_delta();
        let Some(talker) = talker.filter(|_| grid > 0 && self.field_npc_clips_advance()) else {
            return;
        };
        for slot in owed {
            if self.placement_linked_behind(talker, slot) {
                self.tick_npc_clip_slot(slot, grid);
            }
        }
    }

    /// Put the placement channels in the link order `order` (placement
    /// slots) a captured state's actor list holds: a seed seats them in
    /// record order, the scene's own respawns moved some to the tail.
    pub fn seat_placement_link_order(&mut self, order: &[usize]) {
        let n = self
            .field_vm
            .channels
            .iter()
            .position(|c| c.object_bind)
            .unwrap_or(self.field_vm.channels.len());
        self.field_vm.channels[..n].sort_by_key(|c| {
            order
                .iter()
                .position(|&i| i == c.placement_index)
                .unwrap_or(usize::MAX)
        });
    }

    pub(crate) fn tick_npc_clip_slot(&mut self, slot: u8, scale: u16) {
        // A model re-stage left `+0x5C = 0`: the consumer leaves the cursor
        // where it stood (`blez a0,0x80020730` at `0x8002052C`).
        if self.npcs.clip_held.contains(&slot) {
            return;
        }
        self.adopt_live_clip_rate(slot);
        let flags = self.npc_channel_local_flags(slot);
        let live_rate = self
            .npcs
            .clip_rate_live
            .contains(&slot)
            .then(|| self.npc_channel_clip_rate(slot))
            .flatten();
        let frame = self.frame;
        let Some(c) = self.npcs.clip_cursors.get_mut(&slot) else {
            return;
        };
        if let Some(f) = flags {
            c.flags = f;
        }
        self.npcs.clip_tick_undo.insert(slot, (frame, *c));
        if let Some(rate) = live_rate {
            c.rate = rate;
        }
        c.tick_scaled(scale);
        let out = c.flags;
        if flags.is_some()
            && let Some(ch) = self
                .field_vm
                .channels
                .iter_mut()
                .find(|ch| !ch.object_bind && ch.placement_index == usize::from(slot))
        {
            ch.ctx.local_flags = out;
        }
    }

    /// Put a host-bound scene-bank cursor on its actor's live rate.
    ///
    /// The advance reads the actor's `+0x6A` on every tick: the gated arm
    /// folds it through the record's divisor (`lh v0,0x6a(s0)` at
    /// `0x800205C8`), the plain arm takes it whole (`lh a0,0x6a(s0)` at
    /// `0x800205EC`). A placement's header clip is bound by the host from its
    /// clip player, at the step the record gives the template rate, so a
    /// spawn section that rewrote the rate first (`garmel` `P1[5]`: `4C 41
    /// 08`, rate `4`; `P1[7]`: `4C 41 04`, rate `2`) played its header clip
    /// at the template's `8`. A script's own bind
    /// ([`Self::bind_npc_scene_clip`]) already steps live, and a re-bind of
    /// the id already playing is a no-op, so nothing later corrected it.
    ///
    /// Only a scene-bank clip whose record the scene's table describes, on an
    /// actor whose rate word is live: the cursor takes the record's gate and
    /// divisor and joins [`FieldNpcState::clip_rate_live`].
    // REF: FUN_800204F8
    fn adopt_live_clip_rate(&mut self, slot: u8) {
        if self.npcs.clip_rate_live.contains(&slot) || self.npc_party_bank(slot) != Some(false) {
            return;
        }
        if self.npc_channel_clip_rate(slot).is_none() {
            return;
        }
        let Some(c) = self.npcs.clip_cursors.get_mut(&slot) else {
            return;
        };
        let meta = usize::from(c.anim_id)
            .checked_sub(1)
            .and_then(|i| self.locomotion.scene_clip_meta.get(i));
        let Some(&(frames, gated, div)) = meta else {
            return;
        };
        if frames != c.frames {
            return;
        }
        c.scaled_step = gated;
        c.step_div = div;
        self.npcs.clip_rate_live.insert(slot);
    }

    /// The running clip of the field NPC a cross-context op's `target` byte
    /// names (the channel whose script id is `target`, retail's
    /// `FUN_8003C83C` resolution): `Some(Some(cursor))` when the world owns a
    /// cursor for that placement, `Some(None)` for an NPC without one, `None`
    /// when `target` is no live NPC channel.
    pub(crate) fn npc_live_clip_for_target(
        &self,
        target: u8,
    ) -> Option<Option<legaia_engine_scene::field_env::PropAnim>> {
        let chans = if self.field_vm.channels.is_empty() {
            &self.field_vm.stepping_view
        } else {
            &self.field_vm.channels
        };
        let ch = chans
            .iter()
            .find(|c| !c.object_bind && c.ctx.script_id == u16::from(target))?;
        let slot = u8::try_from(ch.placement_index).ok()?;
        Some(self.npcs.clip_cursors.get(&slot).copied())
    }

    /// The world's NPC clip players, by placement slot
    /// (`FieldNpcState::clip_players`).
    pub fn npc_clip_players(&self) -> &std::collections::BTreeMap<u8, FieldClipPlayer> {
        &self.npcs.clip_players
    }

    /// NPC `slot`'s clip player, if it has one.
    pub fn npc_clip_player(&self, slot: u8) -> Option<&FieldClipPlayer> {
        self.npcs.clip_players.get(&slot)
    }

    /// Replace the NPC clip players with a freshly bound scene's (one per
    /// placement whose clip names a record; each slot's cursor is bound by
    /// [`Self::bind_npc_clip_cursor`] beside it).
    pub fn set_npc_clip_players(
        &mut self,
        players: std::collections::BTreeMap<u8, FieldClipPlayer>,
    ) {
        self.npcs.clip_players = players;
    }

    /// One sim tick of the NPC clips: drain the ANIMATE cues
    /// ([`Self::drain_field_anim_cues`]), swap each re-targeted slot's player
    /// into the world's set, then step every player once
    /// ([`Self::step_npc_clip_players`]). Both play hosts call it from their
    /// clip-cue step, after the tick's `A2` / `4C 51` re-targets, and the
    /// headless frame tail runs it, so the players a host draws and the ones
    /// a headless film prices are one set on one clock. Returns the slots
    /// re-targeted, in slot order.
    pub fn run_field_npc_clips(
        &mut self,
        scene_bundle: Option<&PlayerAnmBundle>,
        locomotion_bundle: Option<&PlayerAnmBundle>,
        npc_bundle: impl Fn(u8) -> Option<bool>,
    ) -> Vec<u8> {
        let retargets = self.drain_field_anim_cues(scene_bundle, locomotion_bundle, npc_bundle);
        let slots = retargets.iter().map(|r| r.slot).collect();
        for r in retargets {
            self.npcs.clip_players.insert(r.slot, r.player);
        }
        self.step_npc_clip_players();
        slots
    }

    /// One sim tick of the world's NPC clip players
    /// ([`Self::step_clip_players`] over [`Self::npc_clip_players`]).
    pub fn step_npc_clip_players(&mut self) -> bool {
        let mut players = std::mem::take(&mut self.npcs.clip_players);
        let ran = self.step_clip_players(players.iter_mut().map(|(s, p)| (*s, p)));
        self.npcs.clip_players = players;
        ran
    }

    /// One sim tick of a set of field-NPC clip players: while the field owns
    /// the frame ([`Self::field_npc_clips_advance`]), a slot the world drives
    /// is posed off the world's cursor ([`Self::sync_npc_clip`], the actor's
    /// `+0x62` word as [`Self::tick_npc_clips`] left it this tick) and any
    /// other slot free-runs one frame. Returns whether the players ran.
    ///
    /// The gate is asked **per tick**, as retail's per-actor anim tick is
    /// reached per field frame: a display frame that drains several ticks
    /// across a mode edge (the tick that enters a battle, the one that
    /// returns from it) advances the clips for exactly the ticks the field
    /// owned.
    // REF: FUN_800204F8 (advance half; the world-driven cursor is `World::tick_npc_clips`)
    pub fn step_clip_players<'a>(
        &self,
        players: impl IntoIterator<Item = (u8, &'a mut FieldClipPlayer)>,
    ) -> bool {
        if !self.field_npc_clips_advance() {
            // A slot the world drives still reads its cursor: it is a re-read,
            // not a step. The tick that hands the frame to the pause menu runs
            // the world (whose `tick_npc_clips` moved the cursor) and then
            // flips the mode, and a player left a step behind there was read
            // back up only by the native window's redraw, so the two hosts
            // priced the frame the menu closes on with different poses.
            for (slot, player) in players {
                self.sync_npc_clip(slot, player);
            }
            return false;
        }
        for (slot, player) in players {
            if !self.sync_npc_clip(slot, player) && !self.npcs.clip_held.contains(&slot) {
                player.advance(1);
            }
        }
        true
    }

    /// Pose every NPC clip player whose slot the world drives off the world's
    /// cursor, without stepping any: a redraw's re-read, which covers a
    /// cursor seated with no tick behind it (a scene rebuild, a capture
    /// seed). After a tick's [`Self::run_field_npc_clips`] it is a no-op.
    pub fn sync_npc_clip_players(&mut self) {
        let mut players = std::mem::take(&mut self.npcs.clip_players);
        for (slot, player) in players.iter_mut() {
            self.sync_npc_clip(*slot, player);
        }
        self.npcs.clip_players = players;
    }

    /// Pose `player` from NPC `slot`'s world-owned cursor. `false` when the
    /// world has no cursor for the slot - the player then free-runs.
    pub fn sync_npc_clip(&self, slot: u8, player: &mut FieldClipPlayer) -> bool {
        let Some(c) = self.npcs.clip_cursors.get(&slot) else {
            return false;
        };
        player.set_cursor(c.cursor.max(0) as u32, c.flags & ANIM_CLAMP != 0);
        true
    }

    /// Whether NPC `slot` has a world-owned clip cursor - i.e. something
    /// will latch its `+0x62` end bit.
    pub fn npc_clip_cursor_bound(&self, slot: u8) -> bool {
        self.npcs.clip_cursors.contains_key(&slot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn npc_clips_run_on_the_field_only() {
        let mut w = World::new();
        // The overworld is a field-run scene: its actors' clips tick.
        for mode in [SceneMode::Field, SceneMode::WorldMap] {
            w.mode = mode;
            assert!(w.field_npc_clips_advance(), "{mode:?}");
        }
        for mode in [
            SceneMode::Battle,
            SceneMode::Cutscene,
            SceneMode::Dance,
            SceneMode::Title,
        ] {
            w.mode = mode;
            assert!(!w.field_npc_clips_advance(), "{mode:?}");
        }
    }

    #[test]
    fn cue_drain_empties_both_queues_off_the_field_too() {
        let mut w = World::new();
        w.mode = SceneMode::WorldMap;
        w.locomotion.player_move_cues.push(7);
        w.npcs.anim_cues.insert(3, (1, 5, Vec::new()));
        // No bundles: nothing resolves, but both queues drain - a cue left
        // queued off the field would fire on some later field frame.
        let out = w.drain_field_anim_cues(None, None, |_| Some(false));
        assert!(out.is_empty());
        assert!(w.locomotion.player_move_cues.is_empty());
        assert!(w.npcs.anim_cues.is_empty());
    }

    #[test]
    fn the_world_tail_consumes_every_queue_a_headless_tick_used_to_drop() {
        let mut w = World::new();
        w.mode = SceneMode::Field;
        w.locomotion.player_move_cues.push(7);
        w.npcs.anim_cues.insert(3, (1, 5, Vec::new()));
        let tail = w.step_world_frame_tail(None, None, |_| None);
        assert!(w.locomotion.player_move_cues.is_empty());
        assert!(w.npcs.anim_cues.is_empty());
        // The single-move cue's `+0x5E` latch - the world side a host-less
        // drain used to leave unset.
        assert_eq!(w.npcs.clip_current.get(&3), Some(&5));
        assert!(tail.npc_retargets.is_empty());
    }

    #[test]
    fn vram_effects_drain_their_backlogs_even_when_idle() {
        let mut w = World::new();
        w.mode = SceneMode::Field;
        w.ambient.clut_pending_game_ticks = 9;
        w.ambient.pending_game_ticks = 9;
        let mut vram = psx_tim::Vram::new();
        assert!(!w.step_field_vram_effects(&mut vram, false));
        assert_eq!(w.ambient.clut_pending_game_ticks, 0);
        assert_eq!(w.ambient.pending_game_ticks, 0);
    }

    /// A halt-acquiring CLUT-cell fade holds its target until it has run its
    /// frames, then its teardown clears that channel's `0x400`
    /// (`FUN_801E4794`, `0x801E4B08..0x801E4B24`), not the field context's.
    #[test]
    fn a_held_clut_fade_releases_its_own_target() {
        use crate::world::ClutFadeHolder;
        let mut w = World::new();
        w.mode = SceneMode::Field;
        w.field_vm
            .channels
            .push(legaia_engine_field::field_channels::FieldChannel {
                placement_index: 29,
                ctx: legaia_engine_vm::field::FieldCtx {
                    flags: 0x400,
                    ..Default::default()
                },
                record_offset: 0,
                pc: 0,
                done: false,
                object_bind: false,
            });
        w.field_ctx.flags = 0x400;
        // `CC 1D 61 ..`: cells A / B / dest, eight frames.
        let mut payload = [0u8; 14];
        payload[12] = 8;
        w.spawn_held_clut_cell_fx(&payload, Some(ClutFadeHolder::Npc(29)));
        assert!(w.clut_fade_holds(ClutFadeHolder::Npc(29)));
        w.clock.frame_step = 4;
        let mut vram = psx_tim::Vram::new();
        w.ambient.clut_pending_game_ticks = 1;
        w.step_field_vram_effects(&mut vram, false);
        assert!(w.clut_fade_holds(ClutFadeHolder::Npc(29)));
        w.ambient.clut_pending_game_ticks = 1;
        w.step_field_vram_effects(&mut vram, false);
        assert!(!w.clut_fade_holds(ClutFadeHolder::Npc(29)));
        assert_eq!(w.field_vm.channels[0].ctx.flags & 0x400, 0);
        assert_eq!(w.field_ctx.flags & 0x400, 0x400);
    }

    #[test]
    fn vram_effects_are_off_in_battle() {
        let mut w = World::new();
        w.mode = SceneMode::Battle;
        w.ambient.clut_pending_game_ticks = 9;
        let mut vram = psx_tim::Vram::new();
        assert!(!w.step_field_vram_effects(&mut vram, false));
        assert_eq!(w.ambient.clut_pending_game_ticks, 9);
    }

    /// A slot the world drives reads its cursor off the field too: the tick
    /// that hands the frame to the pause menu leaves no player a step behind
    /// the cursor it moved, for a redraw to read back up on one host only.
    #[test]
    fn a_world_driven_player_follows_its_cursor_under_the_menu() {
        let scene = legaia_engine_field::field_anim::synth_anm_bundle(&[(10, 2), (10, 2), (10, 7)]);
        let player = FieldClipPlayer::from_record(&scene, 2).unwrap();
        let mut w = World::new();
        w.mode = SceneMode::Field;
        w.bind_npc_clip_cursor(3, 3, &player);
        w.npcs.clip_players.insert(3, player);
        w.npcs.clip_cursors.get_mut(&3).unwrap().cursor = 0x30;
        w.mode = SceneMode::Menu;
        assert!(!w.step_npc_clip_players(), "nothing steps under the menu");
        assert_eq!(w.npcs.clip_players[&3].cursor(), 0x30);
    }

    /// Op `4C C0` after a `4C 51` re-target: the draw is taken at the op and
    /// seated as `(rand() % frames) << 4` when the cue's clip binds - retail
    /// binds and seats inside the op (`0x801E260C..0x801E2670`). Without a
    /// move the op draws nothing.
    #[test]
    fn a_phase_draw_seats_on_the_clip_the_cue_binds() {
        let scene = legaia_engine_field::field_anim::synth_anm_bundle(&[(10, 2), (10, 2), (10, 7)]);
        let player = FieldClipPlayer::from_record(&scene, 2).unwrap();
        let mut w = World::new();
        w.mode = SceneMode::Field;
        assert!(!w.randomize_npc_clip_phase(3), "no move: no draw");
        assert!(w.npcs.phase_draws.is_empty());
        let draw = World::new().next_rand();
        w.npcs.anim_cues.insert(3, (1, 3, Vec::new()));
        assert!(w.randomize_npc_clip_phase(3));
        assert!(!w.npcs.clip_cursors.contains_key(&3), "bound by the drain");
        w.bind_npc_clip_cursor(3, 3, &player);
        let c = w.npcs.clip_cursors[&3];
        let frames = u32::from(c.frames);
        assert!(frames > 1);
        assert_eq!(c.cursor, ((draw % frames) << 4) as i16);
        assert!(w.npcs.phase_draws.is_empty());
    }

    /// The spawner's phase draw is taken for the header clip, and only a bind
    /// of that clip seats it: a placement whose prologue binds another clip
    /// first starts that one at frame `0`, as `FUN_800204F8`'s restart leaves
    /// it (`0x8002059C`).
    #[test]
    fn a_spawn_phase_draw_seats_only_on_the_header_clip() {
        let scene = legaia_engine_field::field_anim::synth_anm_bundle(&[(10, 2), (10, 2), (10, 7)]);
        let player = FieldClipPlayer::from_record(&scene, 2).unwrap();
        let draw = World::new().next_rand();

        let mut w = World::new();
        w.mode = SceneMode::Field;
        w.draw_placement_spawn_phase(3, 3);
        w.bind_npc_clip_cursor(3, 3, &player);
        let c = w.npcs.clip_cursors[&3];
        assert_eq!(c.cursor, ((draw % u32::from(c.frames)) << 4) as i16);

        let mut w = World::new();
        w.mode = SceneMode::Field;
        w.draw_placement_spawn_phase(3, 5);
        w.bind_npc_clip_cursor(3, 3, &player);
        assert_eq!(
            w.npcs.clip_cursors[&3].cursor, 0,
            "another clip starts at 0"
        );
        assert!(w.npcs.phase_draws.is_empty(), "the draw is spent");
    }

    /// A spawn prologue's `4C 51` binds and steps its clip inside the field
    /// init, at the departing scene's frame step, so the hosts' bind lands one
    /// step in; a clip the prologue did not seat starts at frame `0`, and a
    /// hold standing at the op keeps the step out.
    #[test]
    fn a_prologue_seat_steps_its_clip_during_the_init() {
        let scene =
            legaia_engine_field::field_anim::synth_anm_bundle(&[(10, 20), (10, 20), (10, 20)]);
        let player = FieldClipPlayer::from_record(&scene, 2).unwrap();
        let mut w = World::new();
        w.mode = SceneMode::Field;
        w.clock.game_tick_live = true;
        w.clock.frame_step = 3;
        w.note_prologue_seat_step(4, 3, 0, 0);
        w.note_prologue_seat_step(5, 2, 0, 0);
        w.note_prologue_seat_step(6, 3, legaia_engine_vm::actor_tick::CLIP_HOLD, 0);
        for slot in [4, 5, 6] {
            w.bind_npc_clip_cursor(slot, 3, &player);
        }
        let step = player.step() as i16;
        assert_eq!(w.npcs.clip_cursors[&4].cursor, 3 * step);
        assert_eq!(w.npcs.clip_cursors[&5].cursor, 0);
        assert_eq!(w.npcs.clip_cursors[&6].cursor, 0);
        assert!(w.npcs.prologue_steps.is_empty());
    }

    /// A prologue that seats a clip and then draws a random phase (`4C 51`
    /// ahead of `4C C0`) stands on the drawn frame: the op's step went into
    /// `+0x68` first and the draw overwrites it (`0x801E2670`). The draw also
    /// spends the step, so the villager's next clip starts at frame `0`.
    #[test]
    fn a_prologues_random_phase_replaces_the_seats_step() {
        let scene = legaia_engine_field::field_anim::synth_anm_bundle(&[(10, 20); 3]);
        let player = |i| FieldClipPlayer::from_record(&scene, i).unwrap();
        let mut w = World::new();
        w.mode = SceneMode::Field;
        w.clock.game_tick_live = true;
        w.clock.frame_step = 3;
        let draw = {
            let mut probe = World::new();
            probe.rng_state = w.rng_state;
            probe.next_rand()
        };
        w.seat_npc_run_anim(4, 3);
        w.note_prologue_seat_step(4, 3, 0, 0);
        assert!(w.randomize_npc_clip_phase(4));
        w.bind_npc_clip_cursor(4, 3, &player(2));
        let c = w.npcs.clip_cursors[&4];
        assert_eq!(c.cursor, ((draw % u32::from(c.frames)) << 4) as i16);
        assert!(w.npcs.prologue_steps.is_empty() && w.npcs.phase_draws.is_empty());
        w.bind_npc_clip_cursor(4, 2, &player(1));
        assert_eq!(w.npcs.clip_cursors[&4].cursor, 0, "nothing is left over");
    }

    /// The other order draws on the clip that stood before (`4C C0`, then
    /// `4C 51`): the seat restarts its own clip at `0` and steps it, so the
    /// draw is lost and the step stands. Two seats in one prologue leave the
    /// second one's step, on the second clip only.
    #[test]
    fn a_prologues_later_seat_restarts_the_clip_and_steps_it() {
        let scene = legaia_engine_field::field_anim::synth_anm_bundle(&[(10, 20); 3]);
        let player = |i| FieldClipPlayer::from_record(&scene, i).unwrap();
        let mut w = World::new();
        w.mode = SceneMode::Field;
        w.clock.game_tick_live = true;
        w.clock.frame_step = 2;
        w.draw_placement_spawn_phase(4, 2);
        w.note_prologue_seat_step(4, 2, 0, 0);
        w.note_prologue_seat_step(4, 3, 0, 0);
        w.bind_npc_clip_cursor(4, 3, &player(2));
        let step = player(2).step() as i16;
        assert_eq!(w.npcs.clip_cursors[&4].cursor, 2 * step);
        assert!(w.npcs.prologue_steps.is_empty() && w.npcs.phase_draws.is_empty());
        // Once the clip plays, a seat of the same clip binds nothing and an
        // earlier record of the slot goes with it.
        w.note_prologue_seat_step(4, 2, 0, 0);
        w.note_prologue_seat_step(4, 3, 0, 0);
        assert!(w.npcs.prologue_steps.is_empty());
        // Clip `0` is no clip, and with no game tick there is no init frame.
        w.note_prologue_seat_step(4, 0, 0, 0);
        w.clock.game_tick_live = false;
        w.note_prologue_seat_step(4, 2, 0, 0);
        assert!(w.npcs.prologue_steps.is_empty());
    }

    /// A clip poked on a frame that runs takes its two steps at the drain. A
    /// prologue's record left on the slot is not a third.
    #[test]
    fn a_prologue_step_is_not_taken_beside_a_pokes_own() {
        let loco = legaia_engine_field::field_anim::synth_anm_bundle(&[(10, 20); 3]);
        let cursor_after = |noted: bool| {
            let mut w = World::new();
            w.mode = SceneMode::Field;
            w.clock.game_tick_live = true;
            w.clock.frame_step = 2;
            w.clock.game_tick_fired = true;
            let party = legaia_engine_field::field_player_clip::PARTY_BANK_FLAG;
            w.field_vm.channels.push(party_channel(3, party));
            if noted {
                w.note_prologue_seat_step(3, 2, 0, 0);
            }
            w.seat_npc_run_anim(3, 2);
            let _ = w.drain_field_anim_cues(None, Some(&loco), |_| Some(true));
            (w.npcs.clip_cursors[&3].cursor, w.npcs.prologue_steps.len())
        };
        assert_eq!(cursor_after(true), cursor_after(false));
    }

    /// A prologue's `22` ends in the same consumer call as its `4C 51`
    /// (`0x801DEAB4`), so its clip lands one step in as well; outside the
    /// pre-run the op leaves nothing behind.
    #[test]
    fn a_prologue_move_steps_its_clip_during_the_init() {
        use legaia_engine_vm::field::{FieldActorHost, FieldCtx};
        let scene = legaia_engine_field::field_anim::synth_anm_bundle(&[(10, 20); 3]);
        let player = FieldClipPlayer::from_record(&scene, 2).unwrap();
        for prerun in [true, false] {
            let mut w = World::new();
            w.mode = SceneMode::Field;
            w.clock.game_tick_live = true;
            w.clock.frame_step = 2;
            w.field_vm.entry_prerun = prerun;
            w.field_vm.executing_channel = Some(4);
            let mut ctx = FieldCtx::default();
            crate::world::FieldHostImpl { world: &mut w }.exec_move(&mut ctx, 3);
            w.bind_npc_clip_cursor(4, 3, &player);
            let steps = if prerun { 2 } else { 0 };
            assert_eq!(w.npcs.clip_cursors[&4].cursor, steps * player.step() as i16);
        }
    }

    /// Op `4C 51` restarts the clip it names even when that clip is already
    /// playing (`+0x5E = -2` ahead of the consumer, `0x801E1A90`), and the
    /// spawner's waiting draw goes with it: a prologue-seated villager starts
    /// its idle at frame `0`.
    #[test]
    fn a_seat_restarts_the_playing_clip_and_drops_the_spawn_draw() {
        let scene = legaia_engine_field::field_anim::synth_anm_bundle(&[(10, 2), (10, 2), (10, 7)]);
        let player = FieldClipPlayer::from_record(&scene, 2).unwrap();
        let mut w = World::new();
        w.mode = SceneMode::Field;
        w.draw_placement_spawn_phase(3, 3);
        w.restart_npc_clip(3, 3, false, true);
        assert!(w.npcs.phase_draws.is_empty());
        w.bind_npc_clip_cursor(3, 3, &player);
        assert_eq!(w.npcs.clip_cursors[&3].cursor, 0);

        // A cursor mid-clip on the seat's own move restarts in place when the
        // world holds no record table for it (a host-held clip).
        w.npcs.clip_cursors.get_mut(&3).unwrap().cursor = 48;
        w.restart_npc_clip(3, 3, true, true);
        assert_eq!(w.npcs.clip_cursors[&3].cursor, 0);
        // So does one whose caller leaves the bind to the hosts (the install
        // pre-run, a `4C D2` re-seat's prologue).
        w.npcs.clip_cursors.get_mut(&3).unwrap().cursor = 48;
        w.restart_npc_clip(3, 3, false, false);
        assert_eq!(w.npcs.clip_cursors[&3].cursor, 0);
        // Another clip is left to the bind.
        w.npcs.clip_cursors.get_mut(&3).unwrap().cursor = 48;
        w.restart_npc_clip(3, 2, true, true);
        assert_eq!(w.npcs.clip_cursors[&3].cursor, 48);
    }

    /// A `4C D2` re-seat restarts the header clip a still-bound cursor plays
    /// and seats the spawner's fresh draw on it.
    #[test]
    fn a_reseat_restarts_the_bound_header_clip_at_the_new_draw() {
        let scene = legaia_engine_field::field_anim::synth_anm_bundle(&[(10, 2), (10, 2), (10, 7)]);
        let player = FieldClipPlayer::from_record(&scene, 2).unwrap();
        let draw = World::new().next_rand();
        let mut w = World::new();
        w.mode = SceneMode::Field;
        w.bind_npc_clip_cursor(3, 3, &player);
        w.npcs.clip_cursors.get_mut(&3).unwrap().cursor = 48;
        w.draw_placement_spawn_phase(3, 3);
        w.restart_respawned_header_clip(3, 3);
        let c = w.npcs.clip_cursors[&3];
        assert_eq!(c.cursor, ((draw % u32::from(c.frames)) << 4) as i16);
        assert!(w.npcs.phase_draws.is_empty());
    }

    /// A model re-stage freezes the clip where the frame before left it, the
    /// frame's own step taken back (`FUN_800204F8` reads `+0x5C = 0` behind
    /// the re-stage), and the next move write lets it run again.
    #[test]
    fn a_model_restage_holds_the_clip_until_the_next_move() {
        let scene = legaia_engine_field::field_anim::synth_anm_bundle(&[(10, 30)]);
        let player = FieldClipPlayer::from_record(&scene, 0).unwrap();
        let mut w = World::new();
        w.mode = SceneMode::Field;
        w.bind_npc_clip_cursor(3, 1, &player);
        w.tick_npc_clips();
        let before = w.npcs.clip_cursors[&3].cursor;
        w.frame += 1;
        w.tick_npc_clips();
        assert_ne!(w.npcs.clip_cursors[&3].cursor, before);
        w.hold_npc_clip(3);
        assert_eq!(
            w.npcs.clip_cursors[&3].cursor, before,
            "the frame's step taken back"
        );
        for _ in 0..4 {
            w.frame += 1;
            w.tick_npc_clips();
        }
        assert_eq!(w.npcs.clip_cursors[&3].cursor, before, "held");
        w.npcs.anim_cues.insert(3, (1, 1, Vec::new()));
        let _ = w.drain_field_anim_cues(None, None, |_| None);
        w.frame += 1;
        w.tick_npc_clips();
        assert_ne!(
            w.npcs.clip_cursors[&3].cursor, before,
            "a move write releases it"
        );
    }

    /// A header clip the host bound steps at the actor's own `+0x6A` once a
    /// spawn section has written it (`4C 41`), as the advance reads the word
    /// on every tick (`0x800205C8` / `0x800205EC`).
    #[test]
    fn a_host_bound_scene_clip_steps_at_the_actors_live_rate() {
        let scene = legaia_engine_field::field_anim::synth_anm_bundle(&[(10, 30)]);
        let player = FieldClipPlayer::from_record(&scene, 0).unwrap();
        let mut w = World::new();
        w.mode = SceneMode::Field;
        w.locomotion.scene_clip_meta = vec![(30, false, 0)];
        let mut ch = party_channel(5, 0);
        ch.ctx.field_6a = 4;
        w.field_vm.channels.push(ch);
        w.field_vm.channels.push(party_channel(6, 0));
        w.bind_npc_clip_cursor(5, 1, &player);
        w.bind_npc_clip_cursor(6, 1, &player);
        let start = (
            w.npcs.clip_cursors[&5].cursor,
            w.npcs.clip_cursors[&6].cursor,
        );
        w.tick_npc_clips();
        assert_eq!(w.npcs.clip_cursors[&5].cursor - start.0, 4, "the live rate");
        assert_eq!(
            w.npcs.clip_cursors[&6].cursor - start.1,
            8,
            "an actor on the template rate keeps the record's step"
        );
        // A party-bank actor's clip takes its gate and divisor from the
        // player, and the actor's live rate with them (`deroa` `P2[9]`'s flat
        // 21: rate `4`, cursor `+8` a frame of two vsyncs).
        let party = legaia_engine_field::field_player_clip::PARTY_BANK_FLAG;
        let mut ch = party_channel(7, party);
        ch.ctx.field_6a = 4;
        w.field_vm.channels.push(ch);
        w.bind_npc_clip_cursor(7, 1, &player);
        let at = w.npcs.clip_cursors[&7].cursor;
        w.tick_npc_clips();
        assert_eq!(w.npcs.clip_cursors[&7].cursor - at, 4);
        // The rate written with the clip already playing (`bubu1` `P2[0]`'s
        // flat 79) counts from the next tick.
        w.field_vm.channels.push(party_channel(8, party));
        w.bind_npc_clip_cursor(8, 1, &player);
        let at = w.npcs.clip_cursors[&8].cursor;
        w.tick_npc_clips();
        assert_eq!(w.npcs.clip_cursors[&8].cursor - at, 8);
        w.field_vm.channels.last_mut().unwrap().ctx.field_6a = 4;
        w.tick_npc_clips();
        assert_eq!(w.npcs.clip_cursors[&8].cursor - at, 12);
    }

    fn party_channel(slot: usize, flags: u32) -> legaia_engine_field::field_channels::FieldChannel {
        legaia_engine_field::field_channels::FieldChannel {
            placement_index: slot,
            ctx: legaia_engine_vm::field::FieldCtx {
                flags,
                ..Default::default()
            },
            record_offset: 0,
            pc: 0,
            done: false,
            object_bind: false,
        }
    }

    /// A party member's gesture binds from the bank its **live** party-bank
    /// bit names, not the one its spawn model implied: the story scripts drop
    /// the bit (`B2 <id> 18`) to play a scene-bank gesture.
    #[test]
    fn an_npc_cue_binds_from_the_bank_the_live_party_bit_names() {
        // Locomotion record 4 is a 10-bone clip, scene record 4 a 10-bone
        // clip of another length - the two banks are told apart by frames.
        let loco = legaia_engine_field::field_anim::synth_anm_bundle(&[(10, 2); 5]);
        let mut scene_recs = vec![(10, 2); 4];
        scene_recs.push((10, 7));
        let scene = legaia_engine_field::field_anim::synth_anm_bundle(&scene_recs);
        let mut w = World::new();
        w.mode = SceneMode::Field;
        let party = legaia_engine_field::field_player_clip::PARTY_BANK_FLAG;
        w.field_vm.channels.push(party_channel(3, party));

        w.npcs.anim_cues.insert(3, (1, 5, Vec::new()));
        let out = w.drain_field_anim_cues(Some(&scene), Some(&loco), |_| Some(true));
        assert_eq!(
            out[0].player.frame_count(),
            2,
            "bit up: the locomotion bank"
        );

        w.field_vm.channels[0].ctx.flags &= !party;
        w.npcs.anim_cues.insert(3, (1, 5, Vec::new()));
        let out = w.drain_field_anim_cues(Some(&scene), Some(&loco), |_| Some(true));
        assert_eq!(out[0].player.frame_count(), 7, "bit down: the scene bank");
    }

    /// A re-target the frame tail binds takes the frame's step there, as
    /// retail's consumer binds and steps in one call before the draw; a
    /// vsync between two game frames binds it unstepped.
    #[test]
    fn an_npc_retarget_steps_on_the_frame_it_binds() {
        let loco = legaia_engine_field::field_anim::synth_anm_bundle(&[(10, 4); 3]);
        let mut w = World::new();
        w.mode = SceneMode::Field;
        w.clock.game_tick_live = true;
        w.clock.frame_step = 2;
        let party = legaia_engine_field::field_player_clip::PARTY_BANK_FLAG;
        w.field_vm.channels.push(party_channel(3, party));
        w.clock.game_tick_fired = true;
        w.npcs.anim_cues.insert(3, (1, 2, Vec::new()));
        let _ = w.drain_field_anim_cues(None, Some(&loco), |_| Some(true));
        let c = w.npcs.clip_cursors[&3];
        assert_eq!(c.anim_id, 2);
        assert!(c.cursor > 0, "stepped on the bind frame: {}", c.cursor);
        w.clock.game_tick_fired = false;
        w.npcs.anim_cues.insert(3, (1, 3, Vec::new()));
        let _ = w.drain_field_anim_cues(None, Some(&loco), |_| Some(true));
        let c = w.npcs.clip_cursors[&3];
        assert_eq!((c.anim_id, c.cursor), (3, 0), "between frames: unstepped");
    }

    /// A clip an install slice bound (`22`, `4C 51`) starts one step in when
    /// the host binds it; a header clip starts at its first frame. `station`'s
    /// villagers read one step over the whole load on the retail film.
    #[test]
    fn an_install_slices_clip_starts_one_step_in() {
        let loco = legaia_engine_field::field_anim::synth_anm_bundle(&[(10, 4); 3]);
        let player = FieldClipPlayer::from_record(&loco, 1).unwrap();
        let mut w = World::new();
        w.mode = SceneMode::Field;
        w.clock.frame_step = 2;
        w.clock.game_tick_live = true;
        w.note_prologue_seat_step(3, 2, 0, 0);
        w.bind_npc_clip_cursor(3, 2, &player);
        w.bind_npc_clip_cursor(4, 2, &player);
        assert_eq!(w.npcs.clip_cursors[&3].cursor, 2 * player.step() as i16);
        assert_eq!(w.npcs.clip_cursors[&4].cursor, 0);
        assert!(w.npcs.prologue_steps.is_empty(), "the bind spends the mark");
    }

    /// A script's poke of a host-bound clip takes two steps at the drain (the
    /// op's consumer call and the actor's own tick); a stream's unforced
    /// request takes one.
    #[test]
    fn a_poked_npc_clip_takes_both_steps_on_its_bind_frame() {
        let loco = legaia_engine_field::field_anim::synth_anm_bundle(&[(10, 4); 3]);
        let mut w = World::new();
        w.mode = SceneMode::Field;
        w.clock.game_tick_live = true;
        w.clock.frame_step = 2;
        w.clock.game_tick_fired = true;
        let party = legaia_engine_field::field_player_clip::PARTY_BANK_FLAG;
        w.field_vm.channels.push(party_channel(3, party));
        w.field_vm.channels.push(party_channel(4, party));
        w.carry_npc_run_anim(3, 2);
        w.seat_npc_run_anim(4, 2);
        let _ = w.drain_field_anim_cues(None, Some(&loco), |_| Some(true));
        let stream = w.npcs.clip_cursors[&3].cursor;
        let poked = w.npcs.clip_cursors[&4].cursor;
        assert!(stream > 0);
        assert_eq!(poked, 2 * stream, "the poke's two steps");
        assert!(w.npcs.poked_cues.is_empty(), "the drain spends the marks");
    }

    /// A clip with the sub-frame gate divides the actor's rate by its own
    /// divisor, once: a poke's first step on an actor whose rate no op has
    /// written is as long as the tick's. `nilboa` `P2[0]` waits for flat
    /// `0x31`'s clip `26` to end (`AD 31 08`), and a shorter first step ends
    /// it a game frame late.
    #[test]
    fn a_poked_party_clip_divides_the_template_rate_once() {
        let mut loco = legaia_engine_field::field_anim::synth_anm_bundle(&[(10, 4); 3]);
        for r in 0..3 {
            let at = loco.record_offsets[r] as usize;
            loco.decoded[at + 1] = 1;
            loco.decoded[at + 6] = 4;
        }
        let mut w = World::new();
        w.mode = SceneMode::Field;
        w.clock.game_tick_live = true;
        w.clock.frame_step = 2;
        w.clock.game_tick_fired = true;
        let party = legaia_engine_field::field_player_clip::PARTY_BANK_FLAG;
        w.field_vm.channels.push(party_channel(3, party));
        w.field_vm.channels.push(party_channel(4, party));
        w.carry_npc_run_anim(3, 2);
        w.seat_npc_run_anim(4, 2);
        // As a record's `A2` leaves it: the word, and a rate no op wrote.
        w.npcs.poke_flags.insert(4, (0, 0));
        let _ = w.drain_field_anim_cues(None, Some(&loco), |_| Some(true));
        let stream = w.npcs.clip_cursors[&3];
        assert!(stream.scaled_step && stream.step_div == 4, "a gated clip");
        assert!(stream.cursor > 0);
        assert_eq!(w.npcs.clip_cursors[&4].cursor, 2 * stream.cursor);
    }

    /// A clip for another skeleton never replaces a bound one: the hosts cut
    /// the actor's mesh to the bound clip's bone count.
    #[test]
    fn an_npc_cue_for_another_skeleton_is_refused() {
        let loco = legaia_engine_field::field_anim::synth_anm_bundle(&[(10, 2), (2, 3)]);
        let mut w = World::new();
        w.mode = SceneMode::Field;
        w.field_vm.channels.push(party_channel(
            3,
            legaia_engine_field::field_player_clip::PARTY_BANK_FLAG,
        ));
        let ten = FieldClipPlayer::from_record(&loco, 0).unwrap();
        w.bind_npc_clip_cursor(3, 1, &ten);
        w.npcs.anim_cues.insert(3, (1, 2, Vec::new()));
        let out = w.drain_field_anim_cues(None, Some(&loco), |_| Some(true));
        assert!(out.is_empty(), "the two-bone record is not a hero pose");
        w.npcs.anim_cues.insert(3, (1, 1, Vec::new()));
        let out = w.drain_field_anim_cues(None, Some(&loco), |_| Some(true));
        assert_eq!(out.len(), 1);
    }

    /// A seated node takes any clip, and draws only under one with a bone
    /// for each of its objects: `urudre2`'s slot 7 spawns with a seven-bone
    /// clip on a six-object model and is posed later by a six-bone one.
    #[test]
    fn a_seated_node_binds_any_clip_and_draws_under_a_matching_one() {
        let loco = legaia_engine_field::field_anim::synth_anm_bundle(&[(7, 2), (6, 3)]);
        let mut w = World::new();
        w.mode = SceneMode::Field;
        w.field_vm.channels.push(party_channel(
            3,
            legaia_engine_field::field_player_clip::PARTY_BANK_FLAG,
        ));
        w.field_vm.channels[0].ctx.field_72 = 0x1000;
        w.seat_npc_node_objects(3, 6);
        let seven = FieldClipPlayer::from_record(&loco, 0).unwrap();
        w.bind_npc_clip_cursor(3, 1, &seven);
        w.set_npc_clip_players([(3, seven)].into_iter().collect());
        assert!(!w.npc_clip_fits_node(3));
        assert!(w.field_npc_draw_pose(3, (100, 200)).is_none());
        w.npcs.anim_cues.insert(3, (1, 2, Vec::new()));
        w.run_field_npc_clips(None, Some(&loco), |_| Some(true));
        assert!(w.npc_clip_fits_node(3));
        assert!(w.field_npc_draw_pose(3, (100, 200)).is_some());
    }
}

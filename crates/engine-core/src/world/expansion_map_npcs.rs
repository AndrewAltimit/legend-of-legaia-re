//! The `World` side of a pack map's NPCs and standable props
//! (`World::expansion.map`).
//!
//! A pack NPC is a field NPC in every way the world models one: its spawn
//! anchor in `npcs.positions` is what the moving-actor collision box, the
//! talk probe and both hosts' draw pose read, and its heading in
//! `npcs.headings` is what it faces. What a retail NPC takes from its MAN
//! record - what it says, where it walks - a pack NPC takes from the map:
//! the talk runs its pack line (or opens its card dealer) and raises the
//! quest event, and its patrol
//! is a loop of scripted walk legs through the motion VM.
//!
//! A standable prop is a floor box: the floor sample takes its top inside
//! the box, so the action-movement body stands, climbs and lands on it, and
//! the retail walk - which climbs nothing - is refused at its edge.
//!
//! All of it is the identity with no pack map active.

use legaia_scene_formats::man_section::ActorPlacement;

use super::World;

/// The glide speed a pack NPC's patrol leg walks at: base step 4
/// (`field_npc_glide_speed(3)`), the pace most of Rim Elm's (`town01`)
/// wandering townsfolk walk at by their own walk-kernel operands (base
/// steps 2 and 4 cover most of them). The motion VM's stand-in
/// `FIELD_NPC_MOTION_SPEED` (8) is a placement with no operand at all, and
/// read as a patrol pace it hurries a villager along at twice a stroll.
pub(crate) const PACK_PATROL_SPEED: u16 = 4;

impl World {
    /// Seat a pack map's NPCs: clear the field NPC state the previous scene
    /// left (a pack map runs no MAN, so the scene entry installs none) and
    /// stand each placement on its tile, facing its compass sector. The
    /// placements are [`legaia_engine_scene::expansion_map::SceneOverride::npcs`];
    /// `facings` and `scenery` are parallel to them. A scenery placement
    /// (`NpcDef::scenery`) takes no anchor: it draws and plays its clip from
    /// its spawn, but nothing collides with it or talks to it.
    pub fn install_expansion_npcs(
        &mut self,
        npcs: &[ActorPlacement],
        facings: &[u8],
        scenery: &[bool],
    ) {
        let n = &mut self.npcs;
        n.dialog.clear();
        n.dialog_prologue.clear();
        n.talk_proxies.clear();
        n.talk_proxy_faces.clear();
        n.talk_proxy_gates.clear();
        n.talk_proxy_ops.clear();
        n.positions.clear();
        n.entry_positions.clear();
        n.glide_y.clear();
        n.headings.clear();
        n.motions.clear();
        n.glide_speeds.clear();
        self.props.walk_touch.clear();
        for (k, (p, &facing)) in npcs.iter().zip(facings).enumerate() {
            let Ok(slot) = u8::try_from(p.index) else {
                continue;
            };
            if !scenery.get(k).copied().unwrap_or(false) {
                self.npcs.positions.insert(slot, (p.world_x, p.world_z));
            }
            self.npcs
                .headings
                .insert(slot, (i16::from(facing & 7) * 0x200 + 0x800) & 0x0FFF);
        }
        self.npcs.entry_positions = self.npcs.positions.clone();
    }

    /// The talk on a pack NPC: when placement `slot` is one of the active
    /// map's NPCs, raise `Talked(id)` for the quests, run its line unless a
    /// quest line the talk raised answers for it, and report the
    /// interaction. Returns whether `slot` was a pack NPC (the
    /// retail interaction then does not run).
    pub(in crate::world) fn expansion_npc_interact(&mut self, interact_id: u8, slot: u8) -> bool {
        let Some(talk) = self
            .expansion
            .map
            .as_ref()
            .and_then(|m| m.talk_gated(slot, |p| self.expansion_prerequisites_hold(p)))
        else {
            return false;
        };
        // A cutscene NPC plays its cutscene in place of its line.
        let played = talk
            .cutscene
            .as_deref()
            .is_some_and(|c| self.expansion_play_cutscene(c));
        // A shop NPC opens its counter (an item shop before a card dealer
        // of the same id); its line is the fallback.
        let opened = played
            || talk.shop.as_deref().is_some_and(|d| {
                let ok = if self.has_item_shop(d) {
                    self.open_item_shop(d)
                } else {
                    self.open_card_dealer(d)
                };
                if !ok {
                    log::warn!("expansion: npc `{}` dealer `{d}` did not open", talk.npc);
                }
                ok
            });
        // The quests hear the talk first: when it starts, completes or
        // reminds a quest that has a line of its own, that line is the
        // NPC's answer, and the NPC's idle line is not said before it - one
        // box per talk, not two.
        let queued = self.expansion.quests.dialog.queued.len();
        self.expansion_talked(&talk.npc);
        let quest_speaks = self.expansion.quests.dialog.queued.len() > queued;
        if !opened
            && !quest_speaks
            && let Some(line) = &talk.line
            && let Err(e) = self.expansion_say(line)
        {
            log::warn!("expansion: npc `{}` line `{line}`: {e:?}", talk.npc);
        }
        self.pending_field_events.push(
            legaia_engine_field::field_events::FieldEvent::FieldInteract { interact_id, slot },
        );
        true
    }

    /// The action button on a pack map with no NPC or prop under the probe:
    /// fire the map's `press` triggers on the tile the player faces (one
    /// tile ahead along the retail facing probe's compass point) or, failing
    /// that, the tile they stand on, then say the line of the prop they face
    /// (`PropDef::line`), then try the tiles one compass point to either
    /// side. The fired events run on the map's next
    /// step (`SceneHost::step_expansion_map`). Returns whether one fired;
    /// `false` with no pack map active.
    pub(in crate::world) fn expansion_press_triggers(&mut self) -> bool {
        let Some(slot) = self.player_actor_slot.map(usize::from) else {
            return false;
        };
        let Some(actor) = self.actors.get(slot).filter(|a| a.active) else {
            return false;
        };
        let ms = &actor.move_state;
        let (x, z) = (i32::from(ms.world_x), i32::from(ms.world_z));
        let sector = self.facing_probe_sector(ms.render_26);
        // The probe point is 64 units ahead; a pack tile is wider, so look a
        // full tile ahead to reach the next one.
        let (dx, dz) = super::config::FIELD_FACING_PROBES[sector];
        let (ax, az) = (x + 2 * i32::from(dx), z - 2 * i32::from(dz));
        let Some(mut map) = self.expansion.map.take() else {
            return false;
        };
        let tiles: Vec<(u16, u16)> = [map.tile_at_world(ax, az), map.tile_at_world(x, z)]
            .into_iter()
            .flatten()
            .collect();
        let ahead = |n: i32| (x + n * i32::from(dx) / 2, z - n * i32::from(dz) / 2);
        // A hero walked into a one-tile thing slides along it and turns with
        // the slide, so what he stands against is one compass point to the
        // side. Those two tiles are asked last: whatever lies straight ahead
        // answers first.
        let beside: Vec<(u16, u16)> = [1, 7]
            .into_iter()
            .filter_map(|turn| {
                let (dx, dz) = super::config::FIELD_FACING_PROBES[(sector + turn) % 8];
                map.tile_at_world(x + 2 * i32::from(dx), z - 2 * i32::from(dz))
            })
            .collect();
        let fired = map.press_gated(&tiles, |p| self.expansion_prerequisites_hold(p))
            || map.examine(&[1, 2, 3, 4].map(ahead))
            || map.press_gated(&beside, |p| self.expansion_prerequisites_hold(p));
        self.expansion.map = Some(map);
        fired
    }

    /// Show pack line `line_id` as a toast: its first page on one row
    /// (`boss_script::banner_text`). Returns whether the line resolved.
    pub fn expansion_toast_line(&mut self, line_id: &str) -> bool {
        let Some(text) = self
            .expansion
            .pack
            .as_ref()
            .and_then(|p| p.dialog.lines.get(line_id))
            .map(legaia_engine_expansion::boss_script::banner_text)
        else {
            return false;
        };
        self.expansion.toasts.push_about(
            text,
            Some(legaia_engine_expansion::toast::ToastSubject::Place),
        );
        true
    }

    /// One tick of the pack NPCs' patrols: each patrolling NPC with no walk
    /// leg in flight stands out its pause at the stop it reached, in its
    /// idle clip, then starts the next leg toward the next stop of its loop
    /// in its walk clip ([`legaia_engine_expansion::map::ActiveMap::patrol_tick`]).
    /// Nobody sets out while a dialogue holds the field, so the NPC being
    /// talked to stays put.
    pub fn step_expansion_npc_patrols(&mut self) {
        use legaia_engine_expansion::map::PatrolStep;
        // A cutscene moves the NPCs itself.
        if self.dialogue_owns_input() || self.expansion.cutscene.active() {
            return;
        }
        let Some(map) = self.expansion.map.as_ref() else {
            return;
        };
        let walkers: Vec<(usize, u8, Option<u8>, Option<u8>)> = map
            .npcs()
            .enumerate()
            .filter(|(_, (_, d))| !d.patrol.is_empty())
            .map(|(n, (slot, d))| (n, slot, d.walk_clip, d.clip))
            .collect();
        for (n, slot, walk_clip, idle_clip) in walkers {
            if self.npcs.motions.contains_key(&slot) || self.expansion_npc_hidden(slot) {
                continue;
            }
            let Some(step) = self.expansion.map.as_mut().and_then(|m| m.patrol_tick(n)) else {
                continue;
            };
            match step {
                PatrolStep::Arrived => {
                    if let Some(clip) = idle_clip {
                        self.carry_npc_run_anim(slot, clip);
                    }
                }
                PatrolStep::Wait => {}
                PatrolStep::SetOut((x, z)) => {
                    // A pack map runs no MAN, so the leg has no walk-kernel
                    // operand to pace it; it strolls at the townsfolk pace.
                    self.npcs
                        .glide_speeds
                        .entry(slot)
                        .or_insert(PACK_PATROL_SPEED);
                    if self.start_field_npc_motion(slot, x, z) {
                        if let Some(m) = self.expansion.map.as_mut() {
                            m.patrol_set_out(n);
                        }
                        if let Some(clip) = walk_clip {
                            // The leg plays the walk clip, as a `4C 51`
                            // walk's move-anim id does.
                            self.carry_npc_run_anim(slot, clip);
                        }
                    }
                }
            }
        }
    }

    /// The pack map's terrain floor under world `(x, z)` in the retail
    /// Y-down frame, `None` with no pack map, no terrain, or off it.
    pub(in crate::world) fn expansion_terrain_floor_y(&self, x: i32, z: i32) -> Option<i32> {
        self.expansion
            .map
            .as_ref()?
            .terrain_floor_at(x, z)
            .map(|h| -h)
    }

    /// The floor height (Y down) of the standable top under world `(x, z)`,
    /// `None` off every top or with no map active.
    pub(in crate::world) fn expansion_floor_top_y(&self, x: i32, z: i32) -> Option<i32> {
        self.expansion
            .map
            .as_ref()?
            .floor_top_at(x, z)
            .map(|top| -i32::from(top))
    }

    /// Whether the retail walk's step from `from` to `to` climbs onto a
    /// standable top higher than the one it stands on: the walk climbs
    /// nothing, so a top is a wall to it. Walking off one, or across one, is
    /// not refused.
    pub(in crate::world) fn expansion_top_blocks_walk(
        &self,
        from: (i16, i16),
        to: (i16, i16),
    ) -> bool {
        let Some(map) = self.expansion.map.as_ref().filter(|m| m.has_floor_tops()) else {
            return false;
        };
        let top = |(x, z): (i16, i16)| map.floor_top_at(i32::from(x), i32::from(z));
        match (top(from), top(to)) {
            (_, None) => false,
            (None, Some(_)) => true,
            (Some(a), Some(b)) => b > a,
        }
    }
}

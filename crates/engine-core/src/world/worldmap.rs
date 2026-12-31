//! World-map ticking, locomotion, entity install/engage, portal auto-engage, NPC dialog, and encounter setup.

use super::*;
use legaia_engine_mode::mode::SceneMode;

/// [`legaia_engine_field::world_map_panel_host::PanelFlagStore`] over the world's shared
/// system flag bank - the engine's `FUN_8003CE64` / `FUN_8003CE08` /
/// `FUN_8003CE34` triple.
struct WorldPanelFlags<'a> {
    world: &'a mut World,
}

impl legaia_engine_field::world_map_panel_host::PanelFlagStore for WorldPanelFlags<'_> {
    fn flag_test(&self, id: i32) -> bool {
        u16::try_from(id).is_ok_and(|i| self.world.system_flag_test(i))
    }
    fn flag_set(&mut self, id: i32) {
        if let Ok(i) = u16::try_from(id) {
            self.world.system_flag_set(i);
        }
    }
    fn flag_clear(&mut self, id: i32) {
        if let Ok(i) = u16::try_from(id) {
            self.world.system_flag_clear(i);
        }
    }
}

impl World {
    /// Drive the world-map controller from this frame's pad.
    ///
    /// The pad word is whatever the host installed via [`World::set_pad`]
    /// before this [`World::tick`]; the "held" mask is the just-pressed
    /// edge (`pad & !pad_prev`), matching the retail newly-pressed word
    /// (`_DAT_8007B874`) that [`WorldMapController::tick`] expects. No-ops
    /// when no controller is installed (e.g. world-map mode entered
    /// without [`World::enter_world_map`]).
    ///
    /// Reads only pad bits, never wall-clock state, so the resulting
    /// controller mutation is deterministic across identical pad streams.
    ///
    /// When overworld entities are installed
    /// ([`Self::install_world_map_entities`]) it also steps each one through
    /// the ported entity SM ([`legaia_engine_field::world_map_entity::step`]): the Idle state drains
    /// the shared encounter countdown and, when it reaches zero with
    /// encounters enabled, latches the configured formation, which this method
    /// then resolves into a battle ([`SceneMode::WorldMap`] → [`SceneMode::Battle`],
    /// returning to the world map on victory). Interactions / portal
    /// transitions surface as [`FieldEvent::FieldInteract`] for the host.
    ///
    /// The per-entity SM itself is ported in [`legaia_engine_field::world_map_entity`]; the encounter
    /// formation resolver it gates is the retail BGM/asset resolver.
    ///
    /// REF: FUN_801DA51C
    /// REF: FUN_800243F0
    pub(crate) fn tick_world_map(&mut self) {
        let pad = self.input.pad();
        let pad_held = pad & !self.input.pad_prev();
        let mut ctrl_sfx = Vec::new();
        let mut open_map_display = false;
        let player_engaged = self.world_map_player_engaged();
        let dev_panel_chords = self.world_map.dev_panel_chords;
        if let Some(ctrl) = &mut self.world_map.ctrl {
            ctrl.player_engaged = player_engaged;
            ctrl.dev_panel_chords = dev_panel_chords;
            // The ramp steps on the game frame. The smooth display spreads the
            // frame's worth over the vsyncs of its step.
            ctrl.entry_fade_vsyncs = if self.toggles.smooth_map_display {
                u8::from(self.clock.actor_vsync_accum < self.clock.frame_step.max(1))
            } else if self.clock.game_tick_fired {
                self.clock.frame_step.max(1)
            } else {
                0
            };
            ctrl.tick(pad, pad_held);
            // Retail runs the top-view screen-dim pass (`FUN_801E75DC`)
            // immediately after the toggle/camera block, gated on
            // `view_mode != 0 && anim_flags & 1` - see
            // `WorldMapController::run_screen_dim`. Walk-mode frames clear it,
            // so this costs one flag test on the common path.
            ctrl.run_screen_dim();
            ctrl_sfx = ctrl.drain_sfx();
            // The fade-up reached `0x100`: retail stores game mode `0xC`,
            // whose handler swaps PROT 0981 in and calls its enter routine.
            // The display's mode-0 frame runs here too, so the black the
            // ramp ended on is held across the hand-off rather than dropped
            // for a frame (retail's mode-12 frame is the disc load).
            if ctrl.map_display_requested {
                open_map_display = true;
            }
        }
        if open_map_display {
            self.world_map.map_display =
                Some(legaia_engine_field::map_display::MapDisplay::enter());
            self.world_map.map_display_pad = self.input.pad();
            self.world_map.map_display_wait = 0;
            // Mode `0x0C` is the PROT 0981 load: a PCSX-Redux film holds it
            // `MAP_DISPLAY_LOAD_VSYNCS` vsyncs between the ramp's hand-off and
            // the display's first frame. The retail-faithful mode waits it out
            // on black, as it does the pause menu's loads.
            self.world_map.map_display_load_hold = if self.toggles.skip_load_holds {
                0
            } else {
                MAP_DISPLAY_LOAD_VSYNCS
            };
            self.pace_map_display();
        }
        // The map-display arm's cue is a `jal FUN_80035B50` (`0x801D0220`) -
        // the same SFX-ring producer the field VM's op `0x36` sub `0` calls -
        // so it rides the ring both hosts already replay
        // (`World::take_sfx_ring_ops`) instead of a queue only tests drained.
        for id in ctrl_sfx {
            self.push_sfx_cue(i16::from(id));
        }
        // Player is "walking" on the overworld this frame when any d-pad
        // direction is held. These are the Up/Right/Down/Left bits the
        // locomotion step ([`Self::step_world_map_locomotion`]) reads - the
        // face buttons (Triangle/Circle/Cross/Square, 0x1000..0x8000) must not
        // count as walking or a confirm press would suppress the talk-to gate.
        const WORLD_MAP_DPAD: u16 = input::PadButton::Up as u16
            | input::PadButton::Right as u16
            | input::PadButton::Down as u16
            | input::PadButton::Left as u16;
        self.world_map.player_walking = pad & WORLD_MAP_DPAD != 0;

        // Talk-to: open / dismiss an adjacent NPC's dialogue on a confirm
        // press. Runs before locomotion so opening a box suppresses movement +
        // portal auto-engage this frame (both gate off `current_dialog`).
        self.tick_world_map_npc_dialog();
        // The talk runner the field drives: a record the action button just
        // engaged starts this frame, and a running one steps on the frame's
        // pad edges. Its ops do the rest - a fishing signboard's `0x3E` arms
        // the minigame warp exactly as a casino cabinet's does in a town.
        self.with_list_two_context(Self::drive_inline_dialogue);
        if !self.dialogue_owns_input()
            && self.dialog.active_inline_prologue.is_none()
            && !self.interaction_timeline_holds_talk_facing()
        {
            self.release_talk_facing();
        }

        // Move the player first, then auto-engage any portal the player just
        // walked onto (sets its SM to Transitioning), so the entity SM step
        // below fires the portal's transition the *same* tick.
        self.step_world_map_locomotion();
        self.auto_engage_world_map_portals();
        // The overworld runs the field overlay's walk tick too (the frame
        // driver `FUN_801D1344` calls `FUN_801D0B90` right before the
        // locomotion controller, `0x801D16EC`, behind the same gate): the
        // step above ran it. Its Incense zero edge raises the wear-off
        // notice, which runs here.
        self.tick_incense_notice();
        // The player's locomotion clip, in the field pump's order: the
        // settle's clip tail binds the base the step above wrote
        // (`jal 0x801D1BA0` at `0x801D1744`, the same call the field pump
        // makes), the system channel's per-tick idle store follows, then the
        // clip advances into the player's `pose_frame`. Without these the
        // overworld figure held its rest pose while it slid across the map.
        // REF: FUN_801D1344, FUN_801D1BA0
        //
        // The settle itself runs every pass, engaged or not: it glides the
        // player onto the floor under him (`0x801D1C30..0x801D1C68`), so on
        // a door's tile he goes on rising or sinking under the exit fade. No
        // ledge hop is posted off the overworld's walk, whose step pair the
        // port does not keep.
        self.locomotion.step_delta = (0, 0);
        self.locomotion.action_drove = false;
        match self.player_actor_slot {
            Some(slot) => self.step_field_vertical(usize::from(slot)),
            None => self.field_settle_clip_tail(),
        }
        self.tick_field_system_channel_clip_reset();
        self.detect_field_actor_motion();
        self.tick_field_player_anim();
        // As in the field arm: `map03` P2[13] grows the Soren from nothing
        // (`CC 2A 40 D8 09 78 00`) and lifts it for `0x2D0` vsyncs
        // (`CC 2A 42 2E 04 D0 02`).
        self.tick_ramp_pool();

        if !self.world_map.entities.is_empty() {
            // Take the entity list out so the SM's host bridge can borrow the
            // world mutably (mirrors the monster-AI-state borrow window).
            let mut entities = std::mem::take(&mut self.world_map.entities);
            for (idx, ctx) in entities.iter_mut().enumerate() {
                let mut host = WorldMapEntityHostImpl { world: self };
                legaia_engine_field::world_map_entity::step(idx, ctx, &mut host);
            }
            self.world_map.entities = entities;
        }

        // Run the one-shot horizon / sky band emitter if something armed its
        // gate this frame (retail `FUN_801D7EA0`). Unarmed frames cost a
        // flag test.
        self.tick_world_map_horizon();

        // The world-map band's panel screen: the six `ctx[+0x54]` panel actors
        // over the shared window system, plus the field party HUD's idle timer.
        self.tick_world_map_panels();

        // The region-keyed random-encounter roll (the `FUN_801D9E1C` path): on
        // each 128-unit tile crossing, roll the active region. No-op without a
        // region tracker, so a camera-only world map is unchanged.
        self.live_world_map_tick();

        // Resolve a latched overworld encounter into a battle. Runs for both
        // the entity-SM countdown path and the region-roll path.
        if let Some(formation_id) = self.world_map.pending_encounter.take() {
            self.begin_world_map_encounter(formation_id);
            self.keep_stride_into_battle();
        }
    }

    /// The live kingdom index (`0x8007B970`): the one the entry fade derives
    /// from the scene PROT base, else the active kingdom scene's.
    pub fn world_map_kingdom_index(&self) -> Option<u8> {
        self.world_map
            .ctrl
            .as_ref()
            .and_then(|c| {
                legaia_engine_field::world_map::kingdom_index_for_scene_base(c.scene_base)
                    .or(c.entry_fade.kingdom_index)
            })
            .or_else(|| kingdom_index_for_scene_label(&self.active_scene_label))
    }

    /// Install the kingdom MAN's world-map location table (`DAT_80073EE0`),
    /// the pointer the MAN loader `FUN_8003AEB0` stores for the map display.
    /// `man` is the decompressed scene MAN, or `None` for a scene without
    /// one. Any open map display is dropped: the table it indexes is gone.
    pub fn install_world_map_locations(&mut self, man: Option<&[u8]>) {
        self.world_map.map_display = None;
        self.world_map.pointer = None;
        self.world_map.pointer_source = None;
        // The installer's own `FUN_800271A8` (`0x8003AF98`) runs under the
        // `OFY = 120` the field init's display-env setup just stored.
        self.world_map.curve_bias = 0;
        self.world_map.locations = man
            .and_then(legaia_scene_formats::place_names::world_map_table)
            .map(|t| {
                t.locations
                    .into_iter()
                    .map(|l| legaia_engine_field::map_display::MapLocation {
                        region: l.region,
                        map_x: l.map_x,
                        map_y: l.map_y,
                        discovery_flag: l.discovery_flag,
                        name: l.name.into_bytes(),
                    })
                    .collect()
            })
            .unwrap_or_default();
    }

    /// One vsync under the map display: its frame clock. The display runs a
    /// frame every five or six vsyncs ([`map_display_frame_vsyncs`]), not
    /// every vsync: the survey view draws the whole kingdom. The fade timer
    /// `0x801CF778` and the one-tile pan (`0x801CEDC8..0x801CEE44`) step once
    /// a frame on that clock.
    ///
    /// The smooth display ([`WorldToggles::smooth_map_display`], the port's
    /// default) keeps that clock for everything that steps on it - the
    /// opening and closing modes, the fade timer, the pointer's handler - and
    /// between its frames runs the interactive mode once a vsync: the pad is
    /// read every vsync and the held d-pad pans through
    /// [`legaia_engine_field::map_display::MapDisplay::pan_smooth`], a tile
    /// per frame's worth of vsyncs. An exit press restarts the clock, so the
    /// fade-out runs its five frames from the press as retail's does.
    ///
    /// REF: FUN_80016B6C (the frame pacer), FUN_801CE850
    pub(crate) fn pace_map_display(&mut self) {
        if self.world_map.map_display_load_hold > 0 {
            self.world_map.map_display_load_hold -= 1;
            if self.world_map.map_display_load_hold > 0 {
                return;
            }
        } else if self.world_map.map_display_wait > 0 {
            self.world_map.map_display_wait -= 1;
            if self.toggles.smooth_map_display && self.map_display_interactive() {
                self.step_map_display(false);
                if !self.map_display_interactive() {
                    self.world_map.map_display_wait = self.map_display_frame_vsyncs() - 1;
                }
            }
            return;
        }
        self.world_map.map_display_wait = self.map_display_frame_vsyncs() - 1;
        let step = map_display_frame_step(self.map_display_mode());
        self.tick_map_display();
        self.owe_clut_walk_step(step);
    }

    /// Vsyncs the map-display frame about to run spans on this kingdom
    /// ([`map_display_frame_vsyncs`]).
    pub(crate) fn map_display_frame_vsyncs(&self) -> u8 {
        map_display_frame_vsyncs(self.world_map_kingdom_index(), self.map_display_mode())
    }

    /// The display's mode word, `0` with none up.
    fn map_display_mode(&self) -> u32 {
        self.world_map.map_display.as_ref().map_or(0, |d| d.mode)
    }

    /// Whether the open display runs a frame on the next tick, from a retail
    /// recording's own passes: how long a frame of the survey takes is
    /// retail's drawing cost, and how long its overlay's load is the drive's.
    /// `loaded` is whether the display has drawn there. A harness seat.
    pub fn seat_map_display_frame(&mut self, opens: bool, loaded: bool) {
        if self.world_map.map_display.is_none() {
            return;
        }
        if self.world_map.map_display_load_hold > 0 {
            // `2` holds through the next tick, `1` ends the load on it.
            self.world_map.map_display_load_hold = if loaded { 1 } else { 2 };
        } else {
            self.world_map.map_display_wait = u8::from(!opens);
        }
    }

    /// The display is up and in its interactive mode (`0x32`).
    fn map_display_interactive(&self) -> bool {
        self.world_map
            .map_display
            .as_ref()
            .is_some_and(|d| d.mode == legaia_engine_field::map_display::MODE_INTERACTIVE)
    }

    /// One frame of the map display: the module tick, its ring cues, and on
    /// the way out the walk frame's fade-in and the hand-back.
    ///
    /// The cues are bare stores into ring slot 0 (`sh id,0x8007B6D8`), not
    /// calls to the cursor producer. The exit fade is
    /// `FUN_801D58F0(2, 0xFFFFFF, 0, 0, 8, 0)` - the field overlay's fade
    /// spawner, which sits past the `0x4000` bytes PROT 0981 replaces.
    ///
    /// REF: FUN_80025F2C (the mode-`0x0D` handler), FUN_801D58F0
    pub fn tick_map_display(&mut self) {
        self.step_map_display(true);
    }

    /// The display tick on a vsync: `frame` is a display frame
    /// ([`Self::map_display_frame_vsyncs`]), and only a frame runs the
    /// pointer's handler. Between frames only the smooth display calls this,
    /// in the interactive mode, whose arm steps no timer.
    fn step_map_display(&mut self, frame: bool) {
        use legaia_engine_field::map_display::{EXIT_FADE, PAD_PAN};
        use legaia_engine_field::world_map_panel_host::packed_pad;
        // The edge word is the change since the display's last read.
        let raw_held = self.input.pad();
        let raw_edge = raw_held & !self.world_map.map_display_pad;
        self.world_map.map_display_pad = raw_held;
        let player = self.world_map_player_xz();
        let kingdom = self.world_map_kingdom_index().map_or(u32::MAX, u32::from);
        let vsyncs = self.map_display_frame_vsyncs();
        let Some(mut display) = self.world_map.map_display.take() else {
            return;
        };
        let smooth = self.toggles.smooth_map_display;
        let held = packed_pad(raw_held);
        let pointer_was_alive = display.pointer_alive;
        let tick = display.tick(
            if smooth { held & !PAD_PAN } else { held },
            packed_pad(raw_edge),
            player,
            &self.world_map.locations,
            kingdom,
        );
        if smooth {
            display.pan_smooth(held, vsyncs);
        }
        for id in tick.sfx {
            self.audio
                .sfx_ring_ops
                .push(legaia_engine_system::sound_state::SfxRingOp::WriteSlot(
                    0, id,
                ));
        }
        if tick.spawn_exit_fade {
            let (kind, from, to, delay, duration, hold) = EXIT_FADE;
            let rgb = |w: u32| [0u32, 8, 16].map(|s| ((w >> s) & 0xFF) as i16);
            legaia_engine_system::fade::spawn_fade(
                &mut self.presentation.fade,
                &legaia_engine_system::fade::FadeTemplate {
                    kind,
                    duration,
                    start_rgb: rgb(from),
                    end_rgb: rgb(to),
                    mode: [delay, hold, 0],
                },
                0,
            );
        }
        // Mode `1` rebuilds the curvature table flat and mode `3` rebuilds it
        // from the saved coefficients (`jal 0x800271A8` at `0x801CE958` and
        // `0x801CEB88`), both under the running frame's `OFY = 114`.
        if display.camera_staged {
            self.world_map.curve_bias = legaia_render_kernels::overworld_curvature::REBUILD_BIAS;
        }
        // Mode `1` seats the pointer (`FUN_80021B04` at `0x801CE9B0`) and
        // mode `4` raises its halt bit (`ori v0,v0,0x8` at `0x801CEBB8`);
        // a halted part draws no more, so the port drops it there.
        match (pointer_was_alive, display.pointer_alive) {
            (false, true) => self.spawn_map_pointer(),
            (true, false) => self.world_map.pointer = None,
            _ => {}
        }
        // The tick's tail calls the pointer's handler every frame
        // (`lw a0,-0x878(v0)` / `lw v0,0xc(a0)` / `jalr v0` at
        // `0x801CEC2C..0x801CEC44`): the mode-13 handler runs no actor-list
        // walk of its own, so this is the only thing that moves it.
        if frame {
            self.tick_map_pointer();
        }
        if !tick.exit {
            self.world_map.map_display = Some(display);
        } else {
            self.world_map.pointer = None;
        }
    }

    /// Install the map display pointer's spawn inputs for this scene: the
    /// PROT 0981 image (`None` off a kingdom map, or when the disc read
    /// failed) and how many TMDs the scene pack holds. The pointer's mesh
    /// selector is the last TMD id the scene load issued (`0x8007BB38`), so
    /// with the pack seated after the five character meshes it names the
    /// pack's last slot. No pointer is installed for an empty pack.
    pub fn install_map_pointer_source(&mut self, image: Option<&[u8]>, pack_len: usize) {
        self.world_map.pointer = None;
        self.world_map.pointer_source = image
            .and_then(legaia_engine_field::map_display::pointer_record)
            .zip(pack_len.checked_sub(1))
            .map(|(record, pack_slot)| super::MapPointerSource {
                record: record.to_vec(),
                pack_slot,
            });
    }

    /// Seat the map pointer on the player, as mode `1` does:
    /// `FUN_80021B04(player + 0x14, player + 0x24, record, 0x1000)` - the
    /// leader's position and render banks, the record with its `model_sel`
    /// patched to the last installed mesh.
    ///
    /// The engine's field parts index the scene pack directly (spawn base
    /// `0`), so the patched selector is carried as that pack slot.
    fn spawn_map_pointer(&mut self) {
        let Some(src) = self.world_map.pointer_source.as_ref() else {
            return;
        };
        let Some(actor) = self
            .player_actor_slot
            .and_then(|s| self.actors.get(s as usize))
        else {
            return;
        };
        let m = &actor.move_state;
        let pos = [m.world_x, m.world_y, m.world_z];
        // The port keeps the leader's `+0x26` half a turn on.
        let rot = [m.render_24, m.render_26.wrapping_sub(0x800), m.render_28];
        let Ok(model_sel) = i16::try_from(src.pack_slot) else {
            return;
        };
        let part = legaia_overlay_images::summon_overlay::SummonPart {
            record_off: 0,
            model_sel,
            reserved: 0,
            bytecode: 4..src.record.len(),
        };
        let mut scene =
            legaia_engine_effects::summon::SummonScene::spawn_parts(&[], &src.record, 0, pos);
        scene.push_parts_scaled(
            &[part],
            &src.record,
            pos,
            rot,
            legaia_engine_field::map_display::POINTER_SCALE,
        );
        self.world_map.pointer = Some(scene);
    }

    /// One call of the pointer's handler: the part tick `FUN_80021DF4`,
    /// whose first call also makes the seater's own VM run.
    fn tick_map_pointer(&mut self) {
        let Some(mut scene) = self.world_map.pointer.take() else {
            return;
        };
        // One handler call covers the whole frame, by the display's own step.
        let step = map_display_frame_step(1);
        scene.channel_delta = u16::from(step) * legaia_engine_effects::summon::RETAIL_CHANNEL_DELTA;
        let mut host = super::vm_hosts::MoveVmHostImpl {
            world: self,
            current_slot: None,
            deferred_writes: std::collections::BTreeMap::new(),
            field_record_words: None,
            child_spawns: Vec::new(),
        };
        scene.tick(&mut host, EFFECT_SCENE_GRAPH_STEP * u16::from(step));
        self.world_map.pointer = Some(scene);
    }

    /// The map pointer's mesh draw, `model_index` a scene-pack slot - the
    /// shape [`Self::active_field_fx_part_draws`] lists. Empty while no
    /// display is up.
    pub fn map_pointer_part_draws(&self) -> Vec<legaia_engine_effects::summon::SummonPartDraw> {
        self.world_map
            .pointer
            .as_ref()
            .map(|s| s.part_draws())
            .unwrap_or_default()
    }

    /// The overworld curvature table's build offset in screen rows, or `None`
    /// off the overworld (the consumers gate on the overworld bit
    /// `_DAT_1F800394 & 1`). Every consumer of the table adds it: the prim
    /// leaves (the hosts' mesh passes), the fog sheets and the drop shadow.
    ///
    /// `0` after a scene load. The map display rebuilds the table twice
    /// inside a running frame, whose `OFY` is `114` where the builder
    /// subtracts `120`, so from its mode `1` on every bent draw sits six
    /// rows higher - through the display and on the walk frame after it.
    ///
    /// REF: FUN_800271A8, FUN_801CE850
    pub fn overworld_curve_bias(&self) -> Option<i16> {
        self.overworld_bit().then_some(self.world_map.curve_bias)
    }

    /// Whether the map display, or the fade-up ramp into it, holds the pad
    /// away from the walk frame's controller `FUN_801D01B0`.
    ///
    /// REF: FUN_801D1344 (the `0x8007BAF4 != 0` head)
    pub fn map_display_owns_pad(&self) -> bool {
        self.world_map.map_display.is_some()
            || self
                .world_map
                .ctrl
                .as_ref()
                .is_some_and(|c| self.mode == SceneMode::WorldMap && c.entry_fade.ramp != 0)
    }

    /// Whether retail's walk-frame pad controller `FUN_801D01B0` would skip
    /// its map-display arm this frame: the player's engaged bit
    /// (`player+0x10 & 0x80000`, tested at `0x801D01E4`), which a running
    /// script record, a committed fight and a scene change in flight all
    /// raise, plus the frame pump's gates in front of the call (the post-warp
    /// hold and an open dialogue, `0x801D16A8..0x801D16E4`).
    ///
    /// REF: FUN_801D01B0
    pub fn world_map_player_engaged(&self) -> bool {
        let actor_engaged = self
            .player_actor_slot
            .and_then(|slot| self.actors.get(slot as usize))
            .is_some_and(|a| a.move_state.flags & 0x0008_0000 != 0);
        actor_engaged
            || self.dialogue_owns_input()
            || legaia_engine_field::field_warp_tile::pad_suppressed(&self.locomotion.warp)
            || self.cutscene_timeline_active()
            || self.script_context_engages_player()
            || self.scene_change_in_flight()
            || self.encounter_owns_player()
    }

    /// Developer opt-in for the overworld panel chords
    /// ([`WorldMapState::dev_panel_chords`]). Hosts call it every frame from
    /// their dev-menu switch.
    pub fn set_world_map_dev_panel_chords(&mut self, on: bool) {
        let was = std::mem::replace(&mut self.world_map.dev_panel_chords, on);
        // The chord that closes a panel goes with the switch: one left open
        // has no other way off the screen.
        if was && !on {
            self.dismiss_world_map_panel();
        }
    }

    /// Take the developer panel actor off the screen, if one is up. A travel
    /// art has already sent its opener by then, which stops the player for
    /// the trip, so the arrival's closing programs run here as they do where
    /// it lands: without them he stood on the spot for good.
    fn dismiss_world_map_panel(&mut self) {
        use legaia_engine_field::world_map_panel_host::PanelActorKind;
        let Some(ctrl) = self.world_map.ctrl.as_mut() else {
            return;
        };
        let travelling = matches!(ctrl.panels.kind, Some(PanelActorKind::TravelArt(_)));
        if !ctrl.panels.dismiss() {
            return;
        }
        log::info!("world-map: panel actor dismissed");
        if travelling {
            self.apply_travel_art_outputs(None, true, None, true);
            self.man_load_resume_programs();
        }
    }

    /// Retail's dev flag `_DAT_8007B868`, which the map display's label pass
    /// reads as "show every place" (`0x801CF3A8`). `0` in retail.
    pub fn map_display_show_all(&self) -> bool {
        self.audio.dual_mode_gate != 0
    }

    /// The map display's mini-map panel this frame
    /// ([`legaia_engine_field::map_display::MapDisplay::chrome`]), `None`
    /// while the display is down, in a fade, or cycled off the panel.
    pub fn map_display_chrome(&self) -> Option<legaia_engine_field::map_display::MapChrome> {
        if self.mode != SceneMode::WorldMap {
            return None;
        }
        self.world_map
            .map_display
            .as_ref()?
            .chrome(self.world_map_player_xz())
    }

    /// The overworld leader's world `(x, z)`, the origin when none is seated.
    pub(crate) fn world_map_player_xz(&self) -> (i32, i32) {
        self.player_actor_slot
            .and_then(|s| self.actors.get(s as usize))
            .map(|a| {
                (
                    i32::from(a.move_state.world_x),
                    i32::from(a.move_state.world_z),
                )
            })
            .unwrap_or((0, 0))
    }

    /// The full-screen subtractive washes the map display's two fades draw
    /// this frame, as `FUN_80024EE4`'s `(layer, blend, packed)` triples: the
    /// L1 fade-up `FUN_800196A4` (`(1, 2, grey)`) and the display's own
    /// timer fade (`(0, 2, grey)`, `0x801CEC4C..0x801CEC90`).
    ///
    /// REF: FUN_800196A4, FUN_80024EE4
    pub fn map_display_fade_push_args(&self) -> Vec<(i16, i16, u32)> {
        let mut out = Vec::new();
        if self.mode != SceneMode::WorldMap {
            return out;
        }
        if let Some(q) = self.world_map.ctrl.as_ref().and_then(|c| c.entry_fade_draw) {
            out.push((1, 2, u32::from(q.grey) * 0x01_01_01));
        }
        // The PROT 0981 load holds the black the ramp ended on.
        if self.world_map.map_display.is_some() && self.world_map.map_display_load_hold > 0 {
            out.push((0, 2, 0xFF_FF_FF));
        } else if let Some(grey) = self.world_map.map_display.as_ref().and_then(|d| {
            if self.toggles.smooth_map_display {
                // The vsyncs since the display's last frame.
                let vsyncs = self.map_display_frame_vsyncs();
                let phase = (vsyncs - 1).saturating_sub(self.world_map.map_display_wait);
                d.fade_grey_between(phase, vsyncs)
            } else {
                d.fade_grey()
            }
        }) {
            out.push((0, 2, u32::from(grey) * 0x01_01_01));
        }
        out
    }

    /// Move the overworld player actor from the held d-pad, bounded by the
    /// scene's walkability grid.
    ///
    /// Held d-pad is remapped through the overworld camera azimuth
    /// ([`world_map_camera_relative_bits`]) so "screen up" walks away from the
    /// follow camera and "screen right" walks screen-right regardless of how
    /// the map is rotated - the same camera-relative remap retail's
    /// `func_0x800467e8` applies, and the counterpart to the field's
    /// [`Self::decode_field_direction`].
    ///
    /// Collision is **not** a separate unknown: the retail world-map-walk
    /// overlay's locomotion is the same `FUN_801d01b0` as the field, colliding
    /// against the same `_DAT_1f8003ec + 0x4000` walkability grid
    /// ([`Self::field_tile_is_wall`]) which [`legaia_engine_scene_host::scene_host::SceneHost::enter_field_scene`]
    /// already loads from the scene's MAP file. Stepping runs through the shared
    /// [`Self::advance_with_collision`], so walls stop the overworld player
    /// exactly as on the field.
    ///
    /// **Speed and clip are the field controller's.** The world-map-walk
    /// overlay's frame pump `FUN_801D1344` and pad controller `FUN_801D01B0`
    /// are instruction-identical to the field overlay's, so the overworld step
    /// is `((base_step * player[+0x72]) >> 12) * DAT_1F800393` - walk / run
    /// off [`Self::field_base_step`] - and the frame writes the same clip base
    /// (idle `2` / walk `1` / run `3`) the settle tail binds
    /// ([`Self::field_settle_clip_tail`]). What differs on a kingdom map is
    /// the multiplier and the base step: each kingdom's entry script sets the
    /// player's `+0x72` to `0xC00` (`CC F8 40 00 0C 00 00`) - the same word
    /// the per-actor draw reads as its render scale - and `_DAT_8007B6A8`
    /// forces the slow step `5`, so a retail frame at the overworld's frame
    /// step `3` walks `10` units ([`WORLD_MAP_FRAME_STEP`], paid out over
    /// three vsync ticks through [`legaia_engine_field::world_map_entity_config::WorldMapState::walk_carry`]).
    ///
    /// No-op without a live player actor, while a dialog owns the frame, in the
    /// top-view debug camera, or while the player's movement-disabled flag
    /// (`+0x10 & 0x80000`) is set (encounter queued / cutscene owns the player).
    ///
    /// REF: FUN_801D01B0 (speed + the clip-base slice `0x801D0424..0x801D04A4`)
    fn step_world_map_locomotion(&mut self) {
        // The overworld's frame pump is the field's `FUN_801D1344`: it drains
        // the post-warp / post-load hold `_DAT_8007B6B4` by the frame step
        // ahead of every gate (`0x801D1618..0x801D1630`), and skips the pad
        // controller while it is non-zero (`0x801D16C8..0x801D16E4`) - the
        // same step `step_field_locomotion` runs in a town.
        self.drain_player_holds();
        if self.pad_controller_runs() {
            self.locomotion.cost_walk = Default::default();
        }
        if self.dialogue_owns_input() {
            return;
        }
        // The map-display fade-up owns the walk frame: while its ramp is live
        // `FUN_801D1344` raises the player's engaged bit, ticks the ramp and
        // returns (`0x801D1368..0x801D1388`) before the pad controller runs,
        // so the party stands still for the eight frames into the display
        // instead of walking on into a door or an encounter tile.
        // REF: FUN_801D1344
        if self.map_display_owns_pad() {
            return;
        }
        // A spawned overworld cutscene timeline owns the player - the opening
        // `map01` fly-in and, in free-roam, a gate-1 walk-on **beat** record
        // (the Drake mist-wall force-walk band, dispatched by
        // `SceneHost::dispatch_walk_on_trigger`). The timeline drives the
        // player's MoveTo choreography, so free locomotion stands down while it
        // plays - the force-walk lock, matching the field walk-on beat.
        if self.cutscene_timeline_active() {
            return;
        }
        // A scene change in flight holds the player where the crossing left
        // it. Retail's entrance record runs to its `0x3F` on the crossing
        // pass and parks (`26 FF FF`), and the context runner raises the
        // player's engaged bit `+0x10 & 0x80000` on every frame it steps the
        // parked record, so `FUN_801D01B0` walks no further: a retail
        // `map01` -> `town0c` film has the bit up and the player standing on
        // the first seat inside the trigger tile from the crossing vsync to
        // MAIN INIT. The port's portal carries no record context, so the
        // parked request is the bit.
        // REF: FUN_801D01B0 (`0x801D01F0`), FUN_80039B7C
        if self.scene_change_in_flight() {
            return;
        }
        // In the top-view debug camera the d-pad scrolls the camera
        // ([`WorldMapController::tick`]); only walk the player in walk mode.
        if self
            .world_map
            .ctrl
            .as_ref()
            .is_some_and(|c| c.is_top_view())
        {
            return;
        }
        let Some(slot) = self.player_actor_slot else {
            return;
        };
        let slot = slot as usize;
        if slot >= self.actors.len() || !self.actors[slot].active {
            return;
        }
        // A committed fight holds the player from the rolling step on, as
        // retail's trigger raises the engaged bit (`0x801DA2C0..0x801DA2D8`).
        // A cutscene record that engages him holds him the same way
        // (`Self::field_player_movement_locked`): without it the released pad
        // stored the idle over the walk `map01` `P2[40]` had named, and the
        // figure of the epilogue slid across the map standing.
        if self.field_player_movement_locked() || self.encounter_owns_player() {
            return;
        }
        // Free from here on: the clamp comes off his clip word ahead of the
        // warp pair (`0x801D16C4..0x801D16E4`).
        if !self.clock.game_tick_live || self.clock.game_tick_fired {
            self.release_free_player_clamp(slot);
        }
        if legaia_engine_field::field_warp_tile::pad_suppressed(&self.locomotion.warp) {
            return;
        }
        // The walk-regen tick, ahead of the pad controller and behind the
        // gate it shares (`0x801D16EC`): walk-regen passives and the Incense
        // window's drain.
        self.tick_field_walk_regen();
        // Held d-pad → camera-relative direction bits. `sx`/`sy` are the raw
        // screen deltas (right / forward); the azimuth remap rotates them into
        // world space against the overworld follow camera.
        let pad = self.input.pad();
        let mut sx = 0i32;
        let mut sy = 0i32;
        if pad & input::PadButton::Up.mask() != 0 {
            sy += 1;
        }
        if pad & input::PadButton::Down.mask() != 0 {
            sy -= 1;
        }
        if pad & input::PadButton::Right.mask() != 0 {
            sx += 1;
        }
        if pad & input::PadButton::Left.mask() != 0 {
            sx -= 1;
        }
        let azimuth = self.world_map.ctrl.as_ref().map(|c| c.azimuth).unwrap_or(0);
        let dir_bits = world_map_camera_relative_bits(azimuth, sx, sy);
        // The frame's direction bits pick the leading probes an object
        // entrance's contact is read from ([`Self::auto_engage_world_map_portals`]),
        // as the field controller's do for a door.
        self.locomotion.last_move_dir_bits = dir_bits;
        // The overworld runs the field's pad controller `FUN_801D01B0`, so the
        // remapped mask goes through the wall-slide resolver before anything
        // reads it (`jal 0x80046494` at `0x801D03EC`): a held cardinal into a
        // wall gains the perpendicular bit of the open side and skids along
        // it, the heading, the clip, the diagonal cut and the step all on the
        // resolved mask. A retail `map03` film held Left into a ridge skids
        // down-left two frames and walks on; without it the player stood
        // against the ridge.
        let dir_bits = if dir_bits != 0 {
            let ms = &self.actors[slot].move_state;
            self.resolve_field_slide(dir_bits, ms.world_x, ms.world_z)
        } else {
            dir_bits
        };
        // The clip base the settle tail strides into the player's clip -
        // the same slice of `FUN_801D01B0` the field step runs, since the
        // overworld runs that very controller.
        if let Some(base) = legaia_engine_field::field_player_clip::locomotion_clip_base(
            self.locomotion.player_clip,
            dir_bits,
            self.field_base_step(),
            self.party.scene_save_allowed,
        ) {
            self.locomotion.clip_base = base;
            self.locomotion.player_party_bank = true;
            // The same frames stamp the clip rate `+0x6A = 8`.
            self.locomotion.player_clip_rate = legaia_engine_field::field_anim::CLIP_RATE as i16;
            if let Some(anim) = &mut self.locomotion.player_anim {
                anim.pad_drove_this_frame = true;
            }
        }
        if dir_bits == 0 {
            self.world_map.walk_carry = 0;
            return;
        }
        // A held direction walks the clip even when a wall blocks the step
        // (retail walks in place), as on the field.
        if let Some(anim) = &mut self.locomotion.player_anim {
            anim.moved_this_frame = true;
        }
        // Record the heading from the world-space movement direction (the same
        // `render_26` field the field path stores from `decode_field_direction`,
        // a PSX 12-bit angle: 4096 = full turn). The world-map walk uses the
        // camera-relative bits rather than `decode_field_direction`, so it must
        // set the heading itself; the player marker reads it to draw a facing
        // tick. Deterministic: same pad + azimuth -> same heading.
        let dz = (dir_bits & 0x1000 != 0) as i32 - (dir_bits & 0x4000 != 0) as i32;
        let dx = (dir_bits & 0x2000 != 0) as i32 - (dir_bits & 0x8000 != 0) as i32;
        if dx != 0 || dz != 0 {
            let heading = (((dx as f32).atan2(dz as f32) / std::f32::consts::TAU * 4096.0).round()
                as i32)
                .rem_euclid(4096) as i16;
            self.actors[slot].move_state.render_26 = heading;
        }
        // speed = ((base_step * player[+0x72]) >> 12) * DAT_1F800393
        // (`0x801D0564..0x801D05C4`), the running frame's own step under the
        // retail walk: `6` units on a frame of two vsyncs, `10` on one of
        // three. The smooth walk spreads the frame of three
        // ([`WORLD_MAP_FRAME_STEP`]).
        let mult = i32::from(self.actors[slot].move_state.field_72);
        let dt = if !self.toggles.smooth_walk && self.clock.game_tick_live {
            i32::from(self.clock.frame_step.max(1))
        } else {
            WORLD_MAP_FRAME_STEP
        };
        let mut speed = ((self.field_base_step() * mult) >> 12) * dt;
        // Terrain slow (`0x801D05B8..0x801D05E8`): the same controller halves
        // the step on an object-grid tile carrying `0x4000` while the scene
        // control byte `+0x61` is `1`, as `step_field_locomotion` does.
        if self.locomotion.scene_ctrl_61 == 1 {
            let ms = &self.actors[slot].move_state;
            let (tx, tz) = (i32::from(ms.world_x) >> 7, i32::from(ms.world_z) >> 7);
            let cell = usize::try_from(tz * 0x80 + tx)
                .ok()
                .and_then(|i| self.terrain.object_cells.get(i).copied())
                .unwrap_or(0);
            if cell & 0x4000 != 0 {
                speed >>= 1;
            }
        }
        // Diagonal normalise: x0.75 only under camera mode 4 with both axes in
        // the resolved mask (`lbu 0x8007B607 >> 4 == 4`, `0x801D05EC..0x801D0614`),
        // the field controller's own gate. Every kingdom camera record holds
        // mode `1` (`0x8007B607 = 0x10` on the `map01` / `map02` / `map03`
        // library states), so an overworld diagonal walks the full `10` units
        // on each axis a frame: a retail `map01` film held Up+Right steps
        // `(+10, +10)` every three vsyncs. A run with no camera composing takes
        // the mode-4 arm, as the field path does.
        if dx != 0 && dz != 0 && self.locomotion.camera_mode_byte.is_none_or(|m| m >> 4 == 4) {
            speed -= speed >> 2;
        }
        if speed <= 0 {
            self.world_map.walk_carry = 0;
            return;
        }
        // Retail commits that frame step in whole 2-unit sub-steps (the
        // stepper loops while the remainder is positive, so `9` walks `10`),
        // once per `dt` vsyncs. The port ticks every vsync: carry the rounded
        // frame step in `1/dt` units and commit the sub-steps it has paid
        // for, so the displacement over time is retail's - `10` units every
        // `3` vsyncs, `130` per `39` - rather than `4` every vsync.
        let frame_units = (speed + FIELD_STEP_UNIT - 1) / FIELD_STEP_UNIT * FIELD_STEP_UNIT;
        if self.pad_controller_runs() {
            self.locomotion.cost_walk = super::field_locomotion::CostWalk {
                dirs: dir_bits,
                units: frame_units,
                moved: false,
            };
        }
        let speed = if self.toggles.smooth_walk {
            let per_sub_step = FIELD_STEP_UNIT * dt;
            let carry = self.world_map.walk_carry + frame_units;
            self.world_map.walk_carry = carry % per_sub_step;
            (carry / per_sub_step) * FIELD_STEP_UNIT
        } else if self.clock.game_tick_fired || !self.clock.game_tick_live {
            // Retail's controller runs once a game frame and commits the
            // whole frame step there (`FUN_801D1344` calls `FUN_801D01B0` from
            // the actor pass), so the player stands still between two frames
            // and reaches a trigger tile or an encounter crossing with the
            // frame's full step taken.
            self.world_map.walk_carry = 0;
            frame_units
        } else {
            0
        };
        if speed <= 0 {
            return;
        }
        let before = {
            let ms = &self.actors[slot].move_state;
            (ms.world_x, ms.world_z)
        };
        self.advance_with_collision(slot, dir_bits, speed);
        // The walk-regen accumulator `_DAT_801F2274`: the locomotion
        // controller's tail adds `DAT_1F800393` on every frame whose step
        // committed (`0x801D08F4..0x801D0928`), on the overworld as on the
        // field - same fill as `step_field_locomotion`.
        {
            let ms = &self.actors[slot].move_state;
            if (ms.world_x, ms.world_z) != before {
                self.locomotion.cost_walk.moved = true;
                self.locomotion.walk_regen_steps = self
                    .locomotion
                    .walk_regen_steps
                    .saturating_add(self.clock.display_frame_step as i32);
            }
        }
        // Terrain follow (gated, like the field walk): snap the player's Y to
        // the continent floor at the new tile. The field path snaps inside
        // `step_field_locomotion`; this path advances directly, so without
        // the snap the overworld figure holds its entry-plane Y and sinks
        // under (or floats over) rising terrain. Same `.MAP` floor LUT the
        // drawn continent heightfield bakes (`FUN_80019278`), so the figure
        // stands on the rendered surface. Under the retail glide
        // ([`crate::world::FieldLocomotion::vertical_settle`]) the settle
        // behind this step owns the footing.
        if self.locomotion.follow_terrain_height && !self.locomotion.vertical_settle {
            let (x, z) = {
                let ms = &self.actors[slot].move_state;
                (ms.world_x as i32, ms.world_z as i32)
            };
            let y = self.sample_field_floor_height(x, z);
            self.actors[slot].move_state.world_y = y as i16;
        }
    }

    /// Per-tile overworld step → region-keyed encounter roll (the world-map
    /// counterpart to [`Self::live_field_tick`]).
    ///
    /// A "step" is the player actor crossing into a new 128-unit tile
    /// (`world >> 7`); each step drives one
    /// [`legaia_engine_battle::region_encounter::RegionEncounterTracker::on_step`] against the
    /// player's current position. A trigger latches
    /// [`legaia_engine_field::world_map_entity_config::WorldMapState::pending_encounter`], which [`Self::tick_world_map`]
    /// resolves into a battle. The RNG comes from the world's shared
    /// deterministic source, drawn only on the trigger branch, so replays stay
    /// bit-identical. No-op without a player actor or region tracker.
    pub(super) fn live_world_map_tick(&mut self) {
        // The region reader runs from the entity handler `FUN_801DA51C`, once
        // per actor game tick (every 3rd vsync on the overworld), so the tile
        // it compares is the one the player stands on at that tick.
        if !self.clock.game_tick_fired {
            return;
        }
        // The roll hold (`EncounterState::roll_hold`): the tick goes to the
        // countdown and the reader, tile cache included, does not run.
        if self.encounters.roll_hold != 0 {
            self.encounters.roll_hold -= 1;
            return;
        }
        // A screen up returns the reader before its tile resync, as on the
        // field.
        if self.region_reader_suspended() {
            return;
        }
        let Some(slot) = self.player_actor_slot else {
            return;
        };
        let (wx, wz) = match self.actors.get(slot as usize) {
            Some(a) => (a.move_state.world_x, a.move_state.world_z),
            None => return,
        };
        let tile = ((wx as i32) >> 7, (wz as i32) >> 7);
        let crossed = match self.world_map.last_tile {
            Some(prev) if prev != tile => {
                self.world_map.last_tile = Some(tile);
                // A seat or warp landing two or more tiles away is not a
                // step to the region reader.
                legaia_engine_battle::region_encounter::is_region_step(prev, tile)
            }
            None => {
                self.world_map.last_tile = Some(tile);
                false
            }
            _ => false,
        };
        if !crossed {
            return;
        }
        // The reader's battle-setup half runs on every step that lands in a
        // region, ahead of the Incense gate and the roll (`0x801DA058..
        // 0x801DA12C`): the stage the step's fight is fought on, and whether
        // the Door items work here.
        self.apply_region_battle_setup_at_player();
        // Roll the active region. Take the tracker out so the RNG closure can
        // borrow `self` (same pattern as the entity-SM borrow window).
        // The Incense window skips the whole roll while it is non-zero
        // (`FUN_801D9E1C` at `0x801DA174`, the same routine the field steps
        // through), so the step counter does not drain either.
        if self.locomotion.walk_regen_window != 0 {
            return;
        }
        // "No encounters" (`WorldToggles::live_gameplay_loop` down) holds the
        // roll as it does in the field: a scripted fight still opens.
        if !self.toggles.live_gameplay_loop {
            return;
        }
        // The engaged / dialogue-pacing / warp gates (`0x801DA130..`): the
        // step onto a door, a scripted walk or an open box rolls nothing. A
        // crossing taken on this same pass is still a queued event here: the
        // host that raises the engaged bit for it drains it behind the tick.
        if self.encounter_roll_held() || self.scene_change_in_flight() {
            return;
        }
        if let Some(mut tracker) = self.world_map.region_tracker.take() {
            tracker.set_modifiers(self.encounter_rate_modifiers());
            // Same per-step condition walk the field path runs: the kingdom
            // MANs carry four story-state variants of the overworld region
            // set, and only one is live.
            tracker.select_group(|flag| self.encounter_condition_flag_test(flag));
            let roll = tracker.on_step(wx, wz, || self.next_rand());
            self.encounters.step_counter = tracker.counter();
            self.encounters.last_formation = tracker.last_formation();
            self.world_map.region_tracker = Some(tracker);
            if let Some(roll) = roll {
                self.world_map.pending_encounter = Some(roll.formation_id as u16);
                // The roll is the same reader's (`FUN_801D9E1C`, from the
                // entity SM `FUN_801DA51C`), so its mode-`8` store is the
                // next game frame's, as a field roll's is. This tick's
                // encounter clock has already run, so one frame is left.
                // `karisto_sol_pre_encounter` rolls on vsync `36` at step `3`,
                // reads mode `8` from `39` and stores the battle-start cue on
                // `46`; held from the roll's next vsync the engine stored it
                // on `43`.
                self.encounters.intro_store_lead = super::encounters::INTRO_STORE_LEAD_TICKS - 1;
            }
        }
    }

    /// Seat the player on raw world `(x, z)` with the floor height sampled
    /// under it, and refresh the per-tile region tables - a debug seat for
    /// frame-pairing a host against a retail save state at the state's own
    /// player position (`play-window`'s `LEGAIA_SEAT`, the play page's
    /// `play_debug_seat`). The caller re-arms its camera's arrival snap
    /// (`Camera::zone.arm_arrival()`), which the world does not own.
    ///
    /// On a field scene the seat is a warp landing, so it also re-centres the
    /// camera window on the new tile as retail's kind-0 warp landing does
    /// (`FUN_80017EC8`): the region box and the windowed static-object list
    /// follow the player instead of staying planned for the entry spawn.
    pub fn debug_seat_player(&mut self, x: i16, z: i16) -> bool {
        let Some(slot) = self.player_actor_slot else {
            return false;
        };
        let y = self.sample_field_floor_height(i32::from(x), i32::from(z)) as i16;
        let Some(a) = self.actors.get_mut(slot as usize) else {
            return false;
        };
        a.move_state.world_x = x;
        a.move_state.world_y = y;
        a.move_state.world_z = z;
        self.refresh_field_regions();
        if self.mode == SceneMode::Field {
            self.recentre_field_window_on_player();
        }
        true
    }

    /// Arm the overworld's developer band for a **picker** entry: walk mode,
    /// with the top-view debug camera and the panel chords reachable through
    /// retail's `_DAT_8007B98C` gate (`ControllerState::debug_enabled`).
    ///
    /// The one rule both play hosts ask: a scene picked by name (the native
    /// `--scene`, the page's scene picker) arms it, and nothing else does -
    /// not a card Load, not a New Game, not a door. Retail ships the byte at
    /// zero. It no longer arms the port's developer panel chords, which bind
    /// L1 over retail's map-display arm: those take the hosts' explicit
    /// developer opt-in ([`Self::set_world_map_dev_panel_chords`]). The page used to arm it on
    /// every entry it ran (a Load included) while the native window armed it
    /// on its CLI entries only, so the same save behaved differently per host.
    ///
    /// Returns whether a world-map controller was there to arm.
    pub fn arm_picker_world_map_debug(&mut self) -> bool {
        let Some(ctrl) = self.world_map.ctrl.as_mut() else {
            return false;
        };
        ctrl.debug_enabled = true;
        ctrl.view_mode = 0;
        true
    }

    /// Route the scene's region-keyed encounter table onto the overworld so
    /// `Self::tick_world_map` rolls random encounters per region. Resets the
    /// step-tile latch. Pair with [`Self::enter_world_map`] (or call after it).
    pub fn set_world_map_regions(
        &mut self,
        table: legaia_engine_battle::region_encounter::RegionEncounterTable,
    ) {
        let mut tracker =
            legaia_engine_battle::region_encounter::RegionEncounterTracker::new(table);
        tracker.set_counter(self.encounters.step_counter);
        tracker.set_last_formation(self.encounters.last_formation);
        self.world_map.region_tracker = Some(tracker);
        self.world_map.last_tile = None;
        self.world_map.seat_hold_tile = None;
        self.refresh_encounter_rollable();
    }

    /// Route the current FIELD scene's region-keyed encounter table so
    /// [`Self::on_field_step`] rolls per *active region* (the retail
    /// `FUN_801D9E1C` rate counter + formation-range pick) instead of the
    /// aggregated mean-rate [`legaia_engine_battle::encounter::EncounterSession`]. The
    /// session stays installed and supplies the transition / grace
    /// bracketing (via [`legaia_engine_battle::encounter::EncounterSession::trigger_with`]);
    /// the region tracker just replaces *which* rate and formation a step
    /// rolls. `None` clears the field tracker (back to the mean path).
    ///
    /// The scene-entry path calls this from the same MAN the mean table is
    /// built from ([`legaia_engine_battle::region_encounter::region_encounter_table_from_man`]),
    /// so a scene whose MAN has no encounter-region section keeps the mean
    /// path untouched.
    pub fn set_field_regions(
        &mut self,
        table: Option<legaia_engine_battle::region_encounter::RegionEncounterTable>,
    ) {
        // Every field scene entry (the world map enters through the same
        // path) runs retail's scene-entry top-up of the shared step counter
        // before any tracker is seeded from it: the one a return still owes.
        self.encounters.return_top_up_owed = false;
        self.top_up_encounter_step_counter();
        self.terrain.region_tracker = table.map(|t| {
            let mut tracker =
                legaia_engine_battle::region_encounter::RegionEncounterTracker::new(t);
            tracker.set_counter(self.encounters.step_counter);
            tracker.set_last_formation(self.encounters.last_formation);
            tracker
        });
        self.refresh_encounter_rollable();
    }

    /// The encounter step counter `_DAT_8007B5FC`.
    pub fn encounter_step_counter(&self) -> i32 {
        self.encounters.step_counter
    }

    /// Write the encounter step counter `_DAT_8007B5FC` - the shared global
    /// and every installed region tracker, which each carry a working copy.
    pub fn set_encounter_step_counter(&mut self, counter: i32) {
        self.encounters.step_counter = counter;
        if let Some(t) = self.terrain.region_tracker.as_mut() {
            t.set_counter(counter);
        }
        if let Some(t) = self.world_map.region_tracker.as_mut() {
            t.set_counter(counter);
        }
    }

    /// Reroll the step counter to a fresh `488..=1460` triangular draw - the
    /// store field-VM op `4C EC` and the op-`0x3E` scripted-formation arm make
    /// (`sw v0, _DAT_8007B5FC` after `jal 0x801DDF48` at `0x801E3500` /
    /// `0x801E077C`).
    ///
    /// REF: FUN_801DDF48 (ported as
    /// [`legaia_engine_battle::region_encounter::encounter_counter_reroll`])
    pub fn reroll_encounter_step_counter(&mut self) {
        let v =
            legaia_engine_battle::region_encounter::encounter_counter_reroll(|| self.next_rand());
        self.set_encounter_step_counter(v);
    }

    /// The scene-entry top-up: below 487 the counter gains half a reroll,
    /// otherwise it carries across the door untouched.
    ///
    /// REF: FUN_8003AB2C (ported as
    /// [`legaia_engine_battle::region_encounter::encounter_counter_scene_entry_top_up`])
    pub fn top_up_encounter_step_counter(&mut self) {
        let c = self.encounters.step_counter;
        let v =
            legaia_engine_battle::region_encounter::encounter_counter_scene_entry_top_up(c, || {
                self.next_rand()
            });
        self.set_encounter_step_counter(v);
    }

    /// Seed `count` overworld entity state machines (all Idle) so
    /// `Self::tick_world_map` drives encounter / interaction gameplay.
    /// Replaces any previously installed set. The retail engine builds one
    /// record per on-map entity from the scene's entity table; the port's
    /// world takes the count and pairs it with the shared encounter state
    /// configured via [`Self::set_world_map_encounter`].
    pub fn install_world_map_entities(&mut self, count: usize) {
        self.world_map.entities = (0..count)
            .map(|_| legaia_engine_field::world_map_entity::WorldMapEntityCtx::default())
            .collect();
        self.world_map.entity_configs.clear();
    }

    /// Seed overworld entities with per-entity [`WorldMapEntityConfig`]s. One
    /// state machine (Idle) is created per config, so encounter zones spawn
    /// their own formation and portals carry their own target map. Replaces any
    /// previously installed set.
    pub fn install_world_map_entities_with_configs(&mut self, configs: Vec<WorldMapEntityConfig>) {
        self.world_map.entities = (0..configs.len())
            .map(|_| legaia_engine_field::world_map_entity::WorldMapEntityCtx::default())
            .collect();
        self.world_map.entity_configs = configs;
        self.world_map.entity_positions.clear();
    }

    /// Seed overworld entities with a per-entity config **and** world position.
    /// One Idle state machine per `(config, position)`. The positions enable
    /// the auto-engage-on-walkover trigger in `Self::tick_world_map` (the
    /// player stepping onto a `Portal` entity's tile fires it). Replaces any
    /// previously installed set. This is the disc-placement seeding path
    /// ([`legaia_engine_scene_host::scene_host::SceneHost::enter_world_map_scene`] feeds it the
    /// classified actor placements + their spawn positions).
    pub fn install_world_map_entities_at(
        &mut self,
        entities: Vec<(WorldMapEntityConfig, (i16, i16))>,
    ) {
        self.world_map.entities = (0..entities.len())
            .map(|_| legaia_engine_field::world_map_entity::WorldMapEntityCtx::default())
            .collect();
        self.world_map.entity_positions = entities.iter().map(|(_, pos)| *pos).collect();
        self.world_map.entity_configs = entities.into_iter().map(|(cfg, _)| cfg).collect();
    }

    /// Auto-engage any walk-onto overworld entity the player is standing on -
    /// a town / dungeon entrance ([`WorldMapEntityConfig::OverworldPortal`]) or
    /// a minigame door ([`WorldMapEntityConfig::MinigameDoor`]).
    ///
    /// The port-side stand-in for retail's per-entity player-position-in-zone
    /// trigger: an entity whose placement tile (`pos >> 7`) matches the player's
    /// current tile is driven to its transition state, exactly as a host
    /// [`Self::engage_world_map_entity`] call would, so the next SM step runs
    /// its transition arm. Only `Idle` entities are engaged, so one fires once
    /// per visit and the player can stand on the tile without re-triggering.
    /// NPC entities are *not* auto-engaged (they are talk-to, not walk-onto).
    /// No-op without entity positions, a player actor, while a dialog owns the
    /// frame, or **while a cutscene timeline is running**.
    ///
    /// The timeline clause is the same refusal retail's locomotion controller
    /// opens with: `FUN_801D01B0`'s first test is the player actor's
    /// `+0x10 & 0x80000` disabled bit, which a cutscene raises, and a player
    /// who is not walking crosses no trigger tile
    /// ([`docs/subsystems/field-locomotion.md`], per-frame flow step 1). The
    /// opening chain's `map01` fly-in is the case that needs it: the leg seats
    /// the party on Rim Elm's own overworld entrance tile and plays an aerial
    /// camera cutscene over it, so an ungated auto-engage warps to `town01` on
    /// the first tick and the fly-in never runs.
    ///
    /// The compare runs once a game pass, behind the player's tick, as the
    /// system channel's does (`FUN_801DA51C`): a crossing seen between two
    /// passes held the player before the pass that eases the camera onto him.
    fn auto_engage_world_map_portals(&mut self) {
        if self.clock.game_tick_live && !self.clock.game_tick_fired {
            return;
        }
        if self.dialogue_owns_input()
            || self.encounter_owns_player()
            || self.cutscene_timeline_active()
            || self.world_map.entity_positions.is_empty()
        {
            return;
        }
        let Some(slot) = self.player_actor_slot else {
            return;
        };
        let Some((wx, wz)) = self
            .actors
            .get(slot as usize)
            .map(|a| (a.move_state.world_x, a.move_state.world_z))
        else {
            return;
        };
        let (px, pz) = ((wx as i32) >> 7, (wz as i32) >> 7);
        // A standing seat holds its tile's portals until the player leaves
        // it (`WorldMapState::seat_hold_tile`).
        match self.world_map.seat_hold_tile {
            Some(hold) if hold == (px, pz) => return,
            Some(_) => self.world_map.seat_hold_tile = None,
            None => {}
        }
        // An object entrance (a `.MAP` object whose bind record runs to a
        // `0x3F` on contact - `map01` P0[10], the Drake castle door) is
        // solid: its collider stops the player a probe's length short of its
        // tile, so the tile compare never fires. Retail posts the contact
        // from the same probe points that refuse the step (`FUN_801CFE4C`'s
        // `FUN_801CFC40` calls); read it the way the field walk-touch does.
        // REF: FUN_801CFC40, FUN_801D5B5C
        let mut probes: Vec<(i32, i32)> = vec![(i32::from(wx), i32::from(wz))];
        for dir in Self::dirs_of_bits(self.locomotion.last_move_dir_bits) {
            for &(dx, dz) in &FIELD_ACTOR_PROBES[dir] {
                probes.push((
                    i32::from(wx.saturating_add(dx)),
                    i32::from(wz.saturating_sub(dz)),
                ));
            }
        }
        let in_contact = |ex: i16, ez: i16| {
            probes.iter().any(|&(qx, qz)| {
                (qx - i32::from(ex)).abs() < FIELD_PROP_BOX_HALF
                    && (qz - i32::from(ez)).abs() < FIELD_PROP_BOX_HALF
            })
        };
        // Collect the portals the player is standing on (still Idle), then
        // engage them - separated so the immutable scan drops before the
        // mutable `engage` borrow.
        let mut to_engage: Vec<usize> = Vec::new();
        for (idx, ctx) in self.world_map.entities.iter().enumerate() {
            if ctx.state != legaia_engine_field::world_map_entity::EntityState::Idle as u16 {
                continue;
            }
            match self.world_map.entity_configs.get(idx) {
                Some(WorldMapEntityConfig::OverworldPortal { .. }) => {}
                // A door whose placement carries an interaction record is
                // talk-to, not walk-onto: the action-button probe runs that
                // record and its own `0x3E` warps
                // ([`Self::world_map_record_talk_slot`]).
                Some(WorldMapEntityConfig::MinigameDoor { slot, .. })
                    if !self.world_map_door_runs_record(*slot) => {}
                _ => continue,
            }
            let Some(&(ex, ez)) = self.world_map.entity_positions.get(idx) else {
                continue;
            };
            let object = matches!(
                self.world_map.entity_configs.get(idx),
                Some(WorldMapEntityConfig::OverworldPortal { object: true, .. })
            );
            if ((ex as i32) >> 7 == px && (ez as i32) >> 7 == pz) || (object && in_contact(ex, ez))
            {
                to_engage.push(idx);
            }
        }
        if to_engage.is_empty()
            && let Some(idx) = self.bio_castle_approach_cue(wx, wz)
        {
            to_engage.push(idx);
        }
        if !to_engage.is_empty() {
            // The hit stands the player idle ahead of this pass's clip tail:
            // the walk-on dispatcher is the call in front of it
            // (`0x801D1D80`), and so is an object's touch post.
            self.field_walk_on_clip_reset();
        }
        for idx in to_engage {
            self.engage_world_map_entity(idx);
        }
    }

    /// The Bio Castle approach cue ([`crate::world::WorldToggles::bio_castle_approach`]):
    /// the index of `map01`'s `jou` door portal when the held direction is
    /// pressing the player into the fused castle's body.
    ///
    /// The body is the four rectangles the `map01` system script paints once
    /// flag `0x3BA` is up (`P1[0]` `0x00A9..0x00BB`): tiles `(94..98, 25)`,
    /// `(95..97, 24..27)` and `(97, 23)`, less `(96, 27)`. A leading-edge
    /// wall probe of the held direction (`FIELD_WALL_PROBES`, the points that
    /// refuse the step) landing on a wall sub-cell of one of those tiles, from
    /// outside them, is the press. The portal is the door trigger's own
    /// (`P2[37]`, installed only once `0x3BA` opens the record), so the
    /// crossing, its flag writes and the arrival seat are the door's. The
    /// grid is only read: the castle stays as solid as retail's.
    ///
    /// Retail has no such cue - its door tile `(95, 23)` is the castle's
    /// north-west corner, reachable from the west alone.
    pub fn bio_castle_approach_cue(&self, wx: i16, wz: i16) -> Option<usize> {
        /// `P2[37]`, the record `map01`'s door trigger `(95, 23)` names.
        const DOOR_RECORD: u8 = 37;
        fn in_body(tx: i32, tz: i32) -> bool {
            (tz == 25 && (94..=98).contains(&tx))
                || ((95..=97).contains(&tx) && (24..=27).contains(&tz) && (tx, tz) != (96, 27))
                || (tx, tz) == (97, 23)
        }
        if !self.toggles.bio_castle_approach || self.active_scene_label != "map01" {
            return None;
        }
        // A press, not a stale direction from a frame the pad stood still.
        if self.input.pad() & 0xF0 == 0 {
            return None;
        }
        if in_body(i32::from(wx) >> 7, i32::from(wz) >> 7) {
            return None;
        }
        let pressed = Self::dirs_of_bits(self.locomotion.last_move_dir_bits).any(|dir| {
            FIELD_WALL_PROBES[dir].iter().any(|&(dx, dz)| {
                let (px, pz) = (wx.saturating_add(dx), wz.saturating_sub(dz));
                self.field_tile_is_wall(px, pz) && in_body(i32::from(px) >> 7, i32::from(pz) >> 7)
            })
        });
        if !pressed {
            return None;
        }
        self.world_map
            .entity_configs
            .iter()
            .position(|cfg| {
                matches!(cfg, WorldMapEntityConfig::OverworldPortal {
                    scene_name, record, object: false, ..
                } if scene_name == "jou" && *record == DOOR_RECORD)
            })
            .filter(|&idx| {
                self.world_map.entities.get(idx).is_some_and(|ctx| {
                    ctx.state == legaia_engine_field::world_map_entity::EntityState::Idle as u16
                })
            })
    }

    /// Open / dismiss an overworld NPC's dialogue on a confirm press.
    ///
    /// The talk-to counterpart of [`Self::auto_engage_world_map_portals`]
    /// (portals are walk-onto, NPCs are talk-to). While a box is up, a
    /// confirm/cancel press (`Cross`/`Circle`) dismisses it: the overworld has
    /// no field VM ticking to run the op-`0x4C` dismiss hook the field path
    /// uses ([`vm_hosts`](crate::world)), so the world map owns the dismiss
    /// directly. Otherwise, a confirm press while the player stands within one
    /// tile of an [`WorldMapEntityConfig::Npc`] that carries inline dialog text
    /// (the `Dialog` op the placement walker found) opens that text against the
    /// scene's MES container - sets [`legaia_engine_field::dialog_state::DialogState::current`] and emits
    /// [`FieldEvent::OpenDialog`], which the host renders through
    /// [`legaia_engine_scene_host::scene_host::SceneHost::open_pending_dialog`], the same panel path
    /// the field VM's op `0x3F` feeds.
    ///
    /// No-op while walking (a held direction is a movement frame, not a
    /// talk-to), without entity positions, or without a player actor. An NPC
    /// with an interaction but no inline text is left to the SM's
    /// [`FieldEvent::FieldInteract`] path unchanged.
    /// Consume the world-map emitter gate and, when armed, build this
    /// frame's horizon bands.
    ///
    /// The trig samples come from [`Self::sin_lut`] - the engine's copy of
    /// the `0x1000`-entry table retail reaches through `_DAT_8007B81C`
    /// (`lw v0,-0x47e4(v0)` at `0x801D7F9C`), which is the **sine** view.
    /// This read the cosine view while both LUTs were left empty, which hid
    /// the quarter-revolution phase error; an empty LUT samples as zero.
    ///
    /// REF: FUN_801d7ea0
    fn tick_world_map_horizon(&mut self) {
        // Take the controller out so the emitter can borrow `self.sin_lut`.
        let Some(mut ctrl) = self.world_map.ctrl.take() else {
            return;
        };
        let frame_step = self.clock.frame_step;
        let lut = &self.sin_lut;
        ctrl.run_horizon_emitter(frame_step, &|i| lut.get(i as usize).copied().unwrap_or(0));
        self.world_map.ctrl = Some(ctrl);
    }

    /// Drive the world-map band's **panel screen** for one frame.
    ///
    /// This is the host side of `legaia_engine_world_views::world_map_panel_host`: it records the
    /// party's stored tile, binds the pad chords that install a panel actor,
    /// steps whichever actor is up, and applies what the frame produced. The
    /// phase machines themselves are the ports in
    /// [`legaia_engine_field::world_map_panel_actors`]; the window system under
    /// them is [`legaia_engine_field::world_map_panel`].
    ///
    /// **The chords are the port's, not retail's.** Retail reaches this band
    /// from debug branches inside the world-map controller; the engine gates
    /// the whole screen behind the same `debug_enabled` flag the top-view
    /// camera toggle uses, and only in walk mode, so the top-view camera's own
    /// d-pad handling is never shadowed:
    ///
    /// | Chord | Actor |
    /// |---|---|
    /// | Square | sub-list picker (`FUN_801ED590`) |
    /// | L1 | brightness fade / flash (`FUN_801ED308`); L1 again releases it |
    /// | L2 | screen-fill fade (`FUN_801EE5D4`) |
    /// | R1 | story-flag window (`FUN_801EF014`) |
    /// | R2 | yes/no text box (`FUN_801EE90C`) |
    /// | Start | return-to-title soft reset (`FUN_801EDF00`) |
    ///
    /// The sub-list's own row-1 confirm takes retail's state-3 hand-off, which
    /// the port binds to installing the Riremito travel art
    /// ([`legaia_engine_field::travel_art_actor`]) - the art then warps the party
    /// back to the tile recorded before the screen opened.
    fn tick_world_map_panels(&mut self) {
        use legaia_engine_field::travel_art_actor::TravelArt;
        use legaia_engine_field::world_map_panel_host::{PanelActorKind, packed_pad};

        if self.world_map.ctrl.is_none() {
            return;
        }
        let raw_held = self.input.pad();
        let raw_edge = raw_held & !self.input.pad_prev();
        let held = packed_pad(raw_held);
        let edge = packed_pad(raw_edge);
        let frame_step = self.clock.frame_step;
        let player_tile = self.player_actor_slot.and_then(|slot| {
            self.actors.get(slot as usize).map(|a| {
                (
                    (a.move_state.world_x as i32) >> 7,
                    (a.move_state.world_z as i32) >> 7,
                )
            })
        });
        let player_pos = self.player_actor_slot.and_then(|slot| {
            self.actors
                .get(slot as usize)
                .map(|a| (a.move_state.world_x, a.move_state.world_z))
        });
        // What a travel art reads off the world: the player's live Y (Rula's
        // lift re-reads `+0x16` every frame) and flag `0x0B`, which its
        // opener program holds until its state 4.
        let travel_env = legaia_engine_field::world_map_panel_host::TravelEnv {
            player_y: self
                .player_actor_slot
                .and_then(|slot| self.actors.get(slot as usize))
                .map(|a| a.move_state.world_y),
            effect_busy: self.system_flag_test(u16::from(
                legaia_engine_field::field_actor_program::FLAG_PLAYER_BUSY,
            )),
        };

        // Take the controller out so the flag-bank adapter can borrow the
        // world mutably (the same borrow window `tick_world_map_horizon` uses).
        let Some(mut ctrl) = self.world_map.ctrl.take() else {
            return;
        };
        let walk_mode = ctrl.view_mode == 0;
        // The port's own chords, behind the hosts' explicit developer opt-in
        // - not the top-view camera's `debug_enabled`, which a scene-picker
        // entry arms: the chords bind L1, and a picked overworld whose L1
        // whited out the screen (and a second L1 sent the party off on the
        // Riremito travel art) instead of opening the map was the result.
        let debug = self.world_map.dev_panel_chords;

        // The stored tile only advances while no panel actor owns the screen,
        // so opening the screen freezes the return point the travel art warps
        // back to - retail's `0x80084624` / `0x8008462C` pair, written on map
        // entry rather than every frame. The record is keyed by the map the
        // party is standing ON - the kingdom index the entry fade derives
        // from the scene PROT base (retail's map word `0x80084628`), with the
        // active kingdom scene label as the fallback when no entry fade has
        // run - NOT the table's own last entry: reading `visited.last()`
        // back fed the table its own output, so the table could never grow
        // past one record however many kingdoms were visited.
        if !ctrl.panels.is_active()
            && let Some((tx, tz)) = player_tile
        {
            let map = legaia_engine_field::world_map::kingdom_index_for_scene_base(ctrl.scene_base)
                .or(ctrl.entry_fade.kingdom_index)
                .or_else(|| kingdom_index_for_scene_label(&self.active_scene_label))
                .map(u32::from)
                .unwrap_or(0);
            ctrl.panels.note_visit(map, tx, tz);
        }

        if debug && walk_mode {
            use input::PadButton as B;
            let pressed = |b: B| raw_edge & b.mask() != 0;
            if !ctrl.panels.is_active() {
                let install = if pressed(B::Square) {
                    Some(PanelActorKind::SubList)
                } else if pressed(B::L1) {
                    Some(PanelActorKind::FadeFlash)
                } else if pressed(B::L2) {
                    Some(PanelActorKind::FillFade)
                } else if pressed(B::R1) {
                    Some(PanelActorKind::FlagWindow)
                } else if pressed(B::R2) {
                    Some(PanelActorKind::TextBox)
                } else if pressed(B::Start) {
                    Some(PanelActorKind::SoftReset)
                } else {
                    None
                };
                if let Some(kind) = install {
                    log::info!("world-map: panel actor {kind:?} installed");
                    ctrl.panels.install(kind, 0x1A);
                }
            } else if pressed(B::Square) {
                // The escape hatch: several arms park instead of exiting, so
                // the chord that opens the screen also closes it.
                self.world_map.ctrl = Some(ctrl);
                self.dismiss_world_map_panel();
                return;
            } else if pressed(B::L1) {
                ctrl.panels.release_flash();
            }
        }

        // The party HUD's idle countdown runs every frame, panel actor or not.
        ctrl.panels
            .tick_party_hud(false, i32::from(ctrl.view_mode), held, player_pos, 1, None);

        ctrl.panels.travel_env = travel_env;
        let mut store = WorldPanelFlags { world: self };
        let frame = ctrl.panels.tick(edge, held, frame_step, &mut store);
        self.world_map.ctrl = Some(ctrl);

        // The panel's ring calls cross to the host ring like the field VM's
        // op-`0x36` ones (`World::take_sfx_ring_ops`); a replace keeps the
        // engine-core mirror's parked-slot delay in step as retail's does.
        for &op in &frame.sfx {
            match op {
                SfxRingOp::ReplaceLast(id) => self.replace_last_sfx_cue(id),
                SfxRingOp::Push(id) => self.push_sfx_cue(id),
                op => self.audio.sfx_ring_ops.push(op),
            }
        }
        for id in &frame.flags_set {
            log::info!("world-map panel: flag window set story flag {id}");
        }
        if frame.retired {
            log::info!(
                "world-map: panel actor retired ({} window(s) still open)",
                self.world_map
                    .ctrl
                    .as_ref()
                    .map(|c| c.panels.windows.open_count())
                    .unwrap_or(0)
            );
        }
        if frame.hand_off {
            // Retail's sub-list state 3 hands the actor on through the handler
            // table; the port binds that arm to the Riremito travel art.
            // (Retail's own state 3 is the `FUN_801D84B4` return-to-title
            // hand-off - see `801ed590.txt`. Retail's production installer
            // of both travel arts is the pause-menu session handler
            // `FUN_801ED308` (handler id `0x30`): a Door of Light / Door of
            // Wind use returns exit code `7` / `8`, and its case 4 turns that
            // into state `6` / `7`, which hand the actor on to handler id
            // `0x29` (`FUN_801EE094`) / `0x2B` (`FUN_801EE328`). The engine
            // runs that hand-off for the two items in
            // `World::tick_pause_session`.)
            if let Some(ctrl) = self.world_map.ctrl.as_mut() {
                log::info!("world-map: sub-list hand-off -> Riremito travel art");
                ctrl.panels
                    .install(PanelActorKind::TravelArt(TravelArt::Riremito), 0x1A);
            }
        }
        if frame.restore_party {
            self.restore_party_hp_mp();
        }
        if frame.travel_unfound {
            log::info!("world-map: travel art found no stored map - nothing happens");
        }
        if frame.reload_executable {
            log::info!("world-map: soft reset reached its executable reload (not acted on)");
        }
        self.apply_travel_art_frame(&frame);
        if let Some(dest) = frame.warp
            && let Some(slot) = self.player_actor_slot
            && let Some(actor) = self.actors.get_mut(slot as usize)
        {
            actor.move_state.world_x =
                dest.x.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
            actor.move_state.world_z =
                dest.z.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
            // `*0x80073EFC = 0`: the arrival's Y term.
            actor.move_state.world_y = dest.y as i16;
            self.world_map.last_tile = None;
            log::info!(
                "world-map: travel art warped the party to ({}, {})",
                dest.x,
                dest.z
            );
            // Retail's resolve stages the destination's scene load
            // (`FUN_8001FD44`), and that load's MAN init resumes the
            // program whose opener ran - Rula's descent (program 2, flag
            // `0x17`) or Riremito's speed restore (program 3, flag `0x0C`).
            // The engine's warp stays on the loaded map, so it runs the
            // same resume here.
            let resumed = self.man_load_resume_programs();
            if !resumed.is_empty() {
                log::info!("world-map: travel-art arrival resumed programs {resumed:?}");
            }
        }
    }

    /// Apply what a travel-art frame did to the world: the phase-0 opener
    /// (flag `0x0B` + scripted-scene program `n`, `0x801EE39C` / Riremito's
    /// twin), the phase exit's pad-hold clear (Riremito `0x801EE168`, Rula
    /// `0x801EE478`), Rula's lift on the player (`0x801EE400..0x801EE4C4`:
    /// live `+0x16`, `+0x10 |= 1`, scratchpad `0x1F800394 |= 0x1000000`) and
    /// Riremito's resolve-time restore of the player
    /// (`0x801EE268..0x801EE294`).
    ///
    /// REF: FUN_801EE328, FUN_801EE094 (the kernel is
    /// `legaia_engine_field::travel_art_actor::TravelArtActor::tick`)
    fn apply_travel_art_frame(
        &mut self,
        frame: &legaia_engine_field::world_map_panel_host::PanelFrame,
    ) {
        self.apply_travel_art_outputs(
            frame.travel_queue_program,
            frame.clear_warp_hold,
            frame.lift_player_y,
            frame.restore_player,
        );
    }

    /// The world half of one travel-art frame, shared by the world-map panel
    /// binding ([`Self::apply_travel_art_frame`]) and the pause-menu session
    /// (`World::tick_pause_session`).
    pub(crate) fn apply_travel_art_outputs(
        &mut self,
        queue_program: Option<u16>,
        clear_warp_hold: bool,
        lift_player_y: Option<i16>,
        restore_player: bool,
    ) {
        use legaia_engine_field::travel_art_actor as ta;
        if let Some(program) = queue_program {
            self.system_flag_set(u16::from(
                legaia_engine_field::field_actor_program::FLAG_PLAYER_BUSY,
            ));
            if self.spawn_scene_program(program).is_some() {
                log::info!("travel art queued opener program {program}");
            }
        }
        if clear_warp_hold {
            self.locomotion.warp.hold = 0;
        }
        if lift_player_y.is_some() {
            self.flags.story_flags |= ta::RULA_LIFT_SCRATCH_FLAG;
        }
        let Some(slot) = self.player_actor_slot else {
            return;
        };
        let Some(actor) = self.actors.get_mut(slot as usize) else {
            return;
        };
        if let Some(y) = lift_player_y {
            actor.move_state.world_y = y;
            actor.move_state.flags |= ta::RULA_LIFT_PLAYER_FLAG;
        }
        if restore_player {
            actor.move_state.field_72 = ta::RIREMITO_RESTORE_SCALE as u16;
            actor.move_state.flags &= !ta::RIREMITO_RESTORE_CLEARED_FLAG;
        }
    }

    /// The party restore `FUN_801EE90C`'s confirm arm asks for: copy each of
    /// the first three character records' **maximum** HP and MP over their
    /// current values.
    ///
    /// Retail's stores are save-block relative (`+0x6CC -> +0x6CE`,
    /// `+0x6D0 -> +0x6D2`); rebased onto a bare `0x414`-byte record by the
    /// `0x5C8` block-to-record distance those are `+0x104 -> +0x106` and
    /// `+0x108 -> +0x10A`, which `legaia_save`'s own schema names as
    /// `hp_max -> hp_cur` and `mp_max -> mp_cur`.
    fn restore_party_hp_mp(&mut self) {
        const PAIRS: [(usize, usize); 2] = [(0x104, 0x106), (0x108, 0x10A)];
        let mut restored = 0usize;
        for member in self.party.roster.members.iter_mut().take(3) {
            let raw = &mut member.raw;
            if raw.len() < 0x10C {
                continue;
            }
            for (src, dst) in PAIRS {
                let v = [raw[src], raw[src + 1]];
                raw[dst] = v[0];
                raw[dst + 1] = v[1];
            }
            restored += 1;
        }
        for slot in 0..restored {
            self.mirror_roster_hp_mp(slot);
        }
        log::info!("world-map panel: restored HP/MP on {restored} party record(s)");
    }

    fn tick_world_map_npc_dialog(&mut self) {
        // A box is up: a confirm/cancel press dismisses it (and the locomotion
        // + auto-engage steps stay gated off `dialogue_owns_input` meanwhile).
        // The outer test covers BOTH channels so a runner-owned conversation
        // can never have a *second* overworld dialogue opened on top of it by
        // the same button edge that is advancing the first.
        if self.dialogue_owns_input() {
            // The inline-script runner, when active, owns dismissal.
            if self.dialog.inline.is_none()
                && (self.input.confirm_pressed() || self.input.cancel_pressed())
            {
                self.dialog.current = None;
                self.pending_field_events.push(FieldEvent::DialogDismissed);
            }
            return;
        }
        // Otherwise a confirm press next to a talkable NPC opens its dialogue,
        // once the touch hold a talk's last page left has drained (the
        // overworld's controller tests it as the field's does, `0x801CAFD4`).
        if self.world_map.player_walking
            || self.dialog.touch_hold != 0
            || !self.input.just_pressed(input::PadButton::Cross)
        {
            return;
        }
        // A placement whose interaction record the field-VM dialogue runner
        // can execute takes the field's own path: the retail facing probe
        // finds it, the interact posts on it, and the record runs from its
        // interaction cursor (`drive_inline_dialogue`, stepped right after
        // this in [`Self::tick_world_map`]).
        if let Some(slot) = self.world_map_record_talk_slot() {
            self.dialog.input_consumed = true;
            self.trigger_field_interact(0, slot);
            self.face_field_npc(slot);
            return;
        }
        // The rest is the simplified-dialogue fallback: an NPC entity's inline
        // text, keyed to its static spawn tile. With the runner on, the probe
        // above is the only talk path, as in retail - a placement whose spawn
        // section parked it in the hide box is not there to be talked to, and
        // one its spawn seated elsewhere (`map02` `P1[6]`'s `23 53 49`) is
        // found at that seat.
        if self.toggles.use_vm_dialogue || self.world_map.entity_positions.is_empty() {
            return;
        }
        let Some(slot) = self.player_actor_slot else {
            return;
        };
        let (px, pz) = match self.actors.get(slot as usize) {
            Some(a) => (
                (a.move_state.world_x as i32) >> 7,
                (a.move_state.world_z as i32) >> 7,
            ),
            None => return,
        };
        // First talkable NPC within one tile (Chebyshev) of the player. An NPC
        // is talkable when it carries inline dialog text or a box-config id.
        let mut open: Option<(u16, Vec<u8>)> = None;
        for (idx, cfg) in self.world_map.entity_configs.iter().enumerate() {
            let (text_id, inline) = match cfg {
                WorldMapEntityConfig::Npc {
                    text_id, inline, ..
                } if text_id.is_some() || !inline.is_empty() => {
                    (text_id.unwrap_or(0), inline.clone())
                }
                _ => continue,
            };
            let Some(&(ex, ez)) = self.world_map.entity_positions.get(idx) else {
                continue;
            };
            if ((ex as i32 >> 7) - px).abs() <= 1 && ((ez as i32 >> 7) - pz).abs() <= 1 {
                open = Some((text_id, inline));
                break;
            }
        }
        if let Some((text_id, inline)) = open {
            self.dialog.current = Some(DialogRequest {
                text_id,
                inline: inline.clone(),
                world_x: 0,
                world_z: 0,
                depth_id: 0,
            });
            self.pending_field_events.push(FieldEvent::OpenDialog {
                text_id,
                inline,
                world_x: 0,
                world_z: 0,
                depth_id: 0,
            });
        }
    }

    /// The placement the overworld action button engages through its own
    /// interaction record, if any.
    ///
    /// The overworld runs the field overlay's pad controller
    /// (`FUN_801D01B0`, from the frame driver `FUN_801D1344`), so its
    /// action button is the field's interaction probe (`FUN_801CF9F4`,
    /// [`Self::field_interact_probe_slot`]): one compass point 64 units
    /// ahead of the player, box-tested at ±72 against every placed actor.
    /// A hit hands the touched placement's record to the dialog SM
    /// (`FUN_80039B7C`), which resumes it past its spawn section. `map03`
    /// `P1[19]`, the Buma fishing signboard, is a record of that shape:
    /// the frozen-lake flag `0x378`, the rod and lure holdings (`4C DC`),
    /// "Do you want to fish?", a 48-frame white fade (`34 01`, `4A 30`)
    /// and only then its `3E 64` warp.
    ///
    /// `None` while the field-VM dialogue runner is off (the simplified
    /// path has nothing to run the record with) or when the probe hits a
    /// placement with no installed record.
    ///
    /// REF: FUN_801CF9F4, FUN_80039B7C, FUN_801D1344
    pub fn world_map_record_talk_slot(&self) -> Option<u8> {
        if !self.toggles.use_vm_dialogue || self.npcs.dialog_prologue.is_empty() {
            return None;
        }
        // The probe lives inside the pad controller, which the frame driver
        // skips while a script context engages the player (`+0x10 &
        // 0x80000`) - the field's gate in `tick_field_interaction_probe`.
        if self.script_context_engages_player()
            || self.field_scripts_held_for_battle()
            || self.encounter_owns_player()
        {
            return None;
        }
        self.field_interact_probe_slot()
            .filter(|slot| self.npcs.dialog_prologue.contains_key(slot))
    }

    /// Whether the overworld minigame door on placement `slot` is entered
    /// through its interaction record (talk-to) rather than the walk-over
    /// fallback: the record is installed and the runner that executes it
    /// is on.
    fn world_map_door_runs_record(&self, slot: u8) -> bool {
        self.toggles.use_vm_dialogue && self.npcs.dialog_prologue.contains_key(&slot)
    }

    /// Host signal that the player engaged overworld entity `idx` (walked onto
    /// a portal tile / pressed confirm on it). Drives the entity SM straight to
    /// its scene-transition state so the next `Self::tick_world_map` runs the
    /// entity's transition arm. No-op for an out-of-range index.
    ///
    /// The arm forks on the config row: an
    /// [`WorldMapEntityConfig::OverworldPortal`] surfaces a
    /// [`legaia_engine_field::field_events::FieldEvent::WorldMapTransition`], while a
    /// [`WorldMapEntityConfig::MinigameDoor`] arms
    /// [`legaia_engine_minigame_scenes::minigame_state::MinigameState::pending_warp`] instead - its payload is a mode-24
    /// sub-id, not a map id.
    ///
    /// Hosts can call this directly; `Self::auto_engage_world_map_portals`
    /// also calls it each tick for any walk-onto entity the player is standing
    /// on (the engine-driven trigger), so an entity installed with a position
    /// via [`Self::install_world_map_entities_at`] fires on walk-over without a
    /// host call.
    pub fn engage_world_map_entity(&mut self, idx: usize) {
        if let Some(ctx) = self.world_map.entities.get_mut(idx) {
            // State 2 = Transitioning: the SM fires `on_scene_transition` and
            // retires the entity on the next tick.
            ctx.state = legaia_engine_field::world_map_entity::EntityState::Transitioning as u16;
        }
    }

    /// `true` while a scene change is requested or parked behind the
    /// streaming actor: a named `0x3F`, a map-id warp, an overworld-portal
    /// crossing not yet drained, or the hold itself.
    pub fn scene_change_in_flight(&self) -> bool {
        self.scene_transition_hold.is_some()
            || self.pending_named_scene_transition.is_some()
            || self.pending_scene_transition.is_some()
            || self
                .pending_field_events
                .iter()
                .any(|e| matches!(e, FieldEvent::WorldMapTransition { .. }))
    }

    /// Remove and return the first pending
    /// [`legaia_engine_field::field_events::FieldEvent::WorldMapTransition`] as
    /// `(dest_index, slot)`.
    ///
    /// The host's scene-transition drain calls this each tick to consume the
    /// overworld-entrance engage the entity SM emitted (walk-onto its tile),
    /// leaving every other queued field event in place. `None` when no
    /// world-map transition is queued. The returned `slot` indexes
    /// [`legaia_engine_field::world_map_entity_config::WorldMapState::entity_configs`], where the
    /// [`WorldMapEntityConfig::OverworldPortal`] that raised it carries the
    /// real CDNAME destination - `dest_index` is only that entrance's `0x3F`
    /// index, never a door-warp map id.
    pub fn take_world_map_transition(&mut self) -> Option<(u16, u8)> {
        let pos = self
            .pending_field_events
            .iter()
            .position(|e| matches!(e, FieldEvent::WorldMapTransition { .. }))?;
        match self.pending_field_events.remove(pos) {
            FieldEvent::WorldMapTransition { dest_index, slot } => Some((dest_index, slot)),
            _ => unreachable!("position matched WorldMapTransition"),
        }
    }

    /// Configure the shared overworld encounter rate. `enabled` is the master
    /// gate, `start_countdown` the initial per-step counter, `formation_id`
    /// the formation an encounter spawns (resolved against
    /// [`crate::world::DiscTables::formation_table`]), and `reset_to` the value the countdown is
    /// reset to after each encounter fires.
    pub fn set_world_map_encounter(
        &mut self,
        enabled: bool,
        start_countdown: i8,
        formation_id: u16,
        reset_to: i8,
    ) {
        self.world_map.encounter = WorldMapEncounterState {
            enabled,
            countdown: start_countdown,
            formation_id,
            reset_to,
        };
    }
}

/// Kingdom index (`0..=2`, the `kingdom_index_for_scene_base` space) for a
/// kingdom overworld CDNAME label - the fallback key
/// [`World::tick_world_map_panels`] stamps visited-map records with when the
/// controller's entry fade has not derived one from a scene PROT base. The
/// three overworld scenes are `map01` (Drake) / `map02` (Sebucus) / `map03`
/// (Karisto), in the same order as the kingdom bundle bases
/// `0x55` / `0xF4` / `0x187`.
fn kingdom_index_for_scene_label(label: &str) -> Option<u8> {
    match label {
        "map01" => Some(0),
        "map02" => Some(1),
        "map03" => Some(2),
        _ => None,
    }
}

#[cfg(test)]
mod frame_walk_tests {
    use super::*;

    /// The retail walk's overworld frame moves `3` units a vsync of its own
    /// frame step, rounded up to a 2-unit sub-step: `6` at two vsyncs (a
    /// `map01` stretch on Mednafen), `10` at three on
    /// PCSX-Redux. It is no fixed `10` a frame.
    #[test]
    fn an_overworld_frame_walks_by_its_own_step() {
        for (step, units) in [(1u8, 4), (2, 6), (3, 10), (4, 12)] {
            let mut w = World::new();
            w.install_field_player(0);
            w.enter_world_map();
            w.party.scene_save_allowed = true;
            w.toggles.smooth_walk = false;
            w.clock.game_tick_live = true;
            w.clock.game_tick_fired = true;
            w.clock.frame_step = step;
            let ms = &mut w.actors[0].move_state;
            ms.field_72 = 0x0C00;
            (ms.world_x, ms.world_z) = (2000, 2000);
            if let Some(c) = w.world_map.ctrl.as_mut() {
                c.view_mode = 0;
            }
            w.set_pad(input::PadButton::Up.mask());
            w.step_world_map_locomotion();
            let ms = &w.actors[0].move_state;
            let moved = (i32::from(ms.world_x) - 2000).abs() + (i32::from(ms.world_z) - 2000).abs();
            assert_eq!(moved, units, "frame step {step}");
        }
    }
}

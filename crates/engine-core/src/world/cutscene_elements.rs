//! The **element channel**: the pool of spawned field-overlay plain-template
//! actors whose handlers live in [`legaia_engine_field::ambient_emitter`]. Its one
//! occupant is the ambient particle emitter (`FUN_801D6058`).
//!
//! It follows the shape `World` already uses for the field overlay's other
//! plain-template actors ([`crate::world::FieldVmState::eased_moves`],
//! `floor_tier_bobs`): one `Vec` per family on the world, advanced together on
//! the frame tick, retired when the kernel says so.
//!
//! Two handlers that read as further element kinds - a "position tween"
//! (`FUN_801D5C08`) and a "teardown" (`FUN_801D5D60`) - are not on this
//! channel: they are the ledge-hop / op-`0x43` arc pair, ported and seated in
//! `legaia_engine_vm::field_ledge_hop_arc` (which carries the template
//! evidence) and `World::script_actors`.
//!
//! # Where the ambient emitter actually comes from
//!
//! The reading that there is "no element-actor dispatch to hang these off"
//! is, for the **ambient emitter**, falsified by the bytes: `0x801D6058` is the `+0x08` handler word of a
//! `0x18`-byte spawn descriptor at `0x801F271C` in the field overlay's own
//! plain-template table - the same table, and the same
//! `[u32 0][u16 0][u16 0xFFFF][u32 handler][u32 0][u32 0][u32 0]` shape, as the
//! floor-ladder oscillator (`0x801F27EC`), the eased move (`0x801F2840`) and
//! the shutter bars (`0x801F2858`) the engine already hosts.
//!
//! Its one spawn site is `0x801D6FD8` in the field overlay:
//! `FUN_80024C88(&pos, 0x801F271C, pool)` with `pos = [s7 + 0xA40, 0,
//! fp + 0xA40]` on the caller's stack, followed by `sh $s0, 0x1a($v0)` - i.e.
//! `+0x1A = 1` on the actor the spawn returned, which selects the emitter's
//! **scene** arm rather than its point arm. The whole site sits behind a
//! `bnez` on `_DAT_8007B8B8`, so it runs only while that global is clear.
//!
//! REF: FUN_80024C88 (the positioned spawn), FUN_801D6058 (the handler)

use crate::world::World;
use legaia_engine_field::ambient_emitter::{AmbientEmitter, AmbientParticle, AmbientScene};
use legaia_engine_field::field_events::FieldEvent;
use legaia_engine_mode::mode::SceneMode;

/// A borrow-free view of [`World::rng_state`], so the channel can feed the
/// ambient emitter the world's own deterministic LCG while the tick holds
/// `&mut self`.
///
/// The emitter consumes exactly as many draws as retail does on the arm it
/// takes, so threading the world's stream through it (rather than a private
/// one) is what keeps a replay reproducible.
pub struct WorldRng(u32);

impl WorldRng {
    /// Seed from [`World::rng_state`].
    pub fn new(state: u32) -> Self {
        WorldRng(state)
    }

    /// The same LCG step [`World::next_rng`] runs. Named `step` rather than
    /// `next` so it cannot be mistaken for an iterator.
    pub fn step(&mut self) -> u32 {
        self.0 = legaia_engine_system::rand::world_lcg_step(self.0);
        self.0
    }

    /// The state to write back to the world.
    pub fn state(&self) -> u32 {
        self.0
    }
}

/// The BIOS `rand()` shaping, applied to the raw [`WorldRng`] state before
/// the element channel's consumers see a draw. One definition for the whole
/// engine: [`legaia_engine_system::rand::bios_rand_shape`].
use legaia_engine_system::rand::bios_rand_shape;

/// Runtime VA of the ambient emitter's spawn descriptor in the field overlay's
/// plain-template table (see the module note).
pub const AMBIENT_EMITTER_TEMPLATE_VA: u32 = 0x801F_271C;

/// The value the spawn site stores into the new actor's `+0x1A`
/// ([`AmbientEmitter::state`]) - the arm selector, `1` = the scene arm.
pub const AMBIENT_EMITTER_SCENE_ARM: i16 = 1;

/// Which handler an element runs.
#[derive(Debug, Clone)]
pub enum ElementKind {
    /// `FUN_801D6058` - the ambient particle emitter.
    AmbientEmitter {
        emitter: AmbientEmitter,
        scene: AmbientScene,
    },
}

/// One live element on the channel.
#[derive(Debug, Clone)]
pub struct CutsceneElement {
    /// The handler.
    pub kind: ElementKind,
    /// `+0x10` bit `8` - the element's own done bit. A done element is retired
    /// at the end of the frame that set it.
    pub done: bool,
}

/// What one frame of the channel produced, for a host to act on.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ElementFrame {
    /// Particles the ambient emitters spawned this frame.
    pub particles: Vec<AmbientParticle>,
    /// How many elements retired this frame.
    pub retired: usize,
    /// Cycles the ambient emitter's tick ran, its spawn calls among them;
    /// `None` on a frame it did not run with its gate up.
    pub emitter_cycles: Option<u32>,
}

impl ElementFrame {
    /// `true` when the channel did nothing at all.
    pub fn is_empty(&self) -> bool {
        self.particles.is_empty() && self.retired == 0
    }
}

impl World {
    /// Spawn the ambient particle emitter on its **scene** arm - the one arm
    /// the retail spawn site at `0x801D6FD8` selects (`+0x1A = 1`).
    ///
    /// REF: FUN_801D6058, FUN_80024C88
    pub fn spawn_ambient_emitter(&mut self, scene: AmbientScene) {
        self.cutscene.elements.push(CutsceneElement {
            kind: ElementKind::AmbientEmitter {
                emitter: AmbientEmitter {
                    state: AMBIENT_EMITTER_SCENE_ARM,
                    actor_x: 0,
                    actor_y: 0,
                },
                scene,
            },
            done: false,
        });
    }

    /// The **producer**: retail's one element spawn on a field entry.
    ///
    /// `FUN_801D6704` (field MAIN INIT) reaches `0x801D6FB8..0x801D6FE0` only
    /// when the field-entry mode word `_DAT_8007B8B8` is zero
    /// ([`legaia_engine_system::mode_entry_init::FieldEntryMode::Cold`], which is every
    /// ordinary scene change), and there it runs
    /// `FUN_80024C88(&pos, 0x801F271C, pool)` and stores `1` into the returned
    /// actor's `+0x1A` - the emitter's **scene** arm. `pos` is
    /// `(s7 + 0xA40, 0, fp + 0xA40)`, which the scene arm never reads: it
    /// samples points across the `DAT_1F8003E8..EB` span instead. So the
    /// spawn is one per field entry, positionless, and there is exactly one
    /// of it - which is what [`Self::install_field_scene_elements`] enforces
    /// by clearing any previous emitter first.
    ///
    /// The emitter is spawned with its master gate **clear**. That gate is
    /// `_DAT_8007B854`, and it has exactly six references disc-wide: two SCUS
    /// clears (`0x800259AC`, `0x8003B690`), one SCUS reader in the field
    /// render pass (`0x80026EBC`, gated on game mode `3`), the emitter's own
    /// first instruction (`0x801D605C`) and **two field-VM writers** -
    /// `0x801E0F38` sets it, `0x801E0F44` clears it, the sub-`0` and sub-`1`
    /// arms of the op-`0x4C` outer-nibble-`3` jump table at `0x801CEEB8`. So
    /// ambient particles are script-driven per scene, and an emitter spawned
    /// with the gate clear emits nothing until a script raises it - which is
    /// what [`Self::set_ambient_particles_enabled`] is for.
    ///
    /// PORT: FUN_801D6704
    ///
    /// WIRED: the field arm of `Scene::enter_field_scene`
    /// (`scene_host/scene_entry.rs`) calls this beside the
    /// `legaia_engine_system::mode_entry_init::field_spawn` that seats the player, so every
    /// cold field entry on both hosts installs exactly one emitter. What no
    /// host yet DRAWS is the particles themselves: the channel fills
    /// `ElementFrame::particles` every frame and no renderer consumes them,
    /// because retail's per-particle actor (`FUN_801D629C`) is a separate
    /// template family the port has no producer for.
    ///
    /// REF: FUN_80024C88 (the positioned spawn), FUN_801D6058 (the handler)
    pub fn install_field_scene_elements(
        &mut self,
        entry_mode: legaia_engine_system::mode_entry_init::FieldEntryMode,
        span: legaia_engine_field::ambient_emitter::SceneSpan,
    ) {
        if entry_mode != legaia_engine_system::mode_entry_init::FieldEntryMode::Cold {
            return;
        }
        self.cutscene
            .elements
            .retain(|el| !matches!(el.kind, ElementKind::AmbientEmitter { .. }));
        // What the departing scene's emitter last ran is no work of the new
        // one's, whose first frame is priced before it has ticked.
        self.cutscene.element_frame = ElementFrame::default();
        self.spawn_ambient_emitter(AmbientScene {
            // `_DAT_8007B854`: cleared by SCUS, raised only by the field VM.
            enabled: false,
            // `_DAT_1F800394 & 1` - the world-map render-policy bit, clear in
            // an ordinary field scene.
            dense: false,
            span,
            camera_x: 0,
            camera_y: 0,
        });
    }

    /// Raise or clear the ambient-particle master gate `_DAT_8007B854` on
    /// every live emitter.
    ///
    /// This is the sink for op `0x4C` outer nibble `3`, sub-ops `0` and `1`
    /// (`0x801E0F2C` / `0x801E0F3C` off the jump table at `0x801CEEB8`).
    /// Retail keeps the gate in one word and the emitter re-reads it every
    /// frame; the port keeps a copy per element, so the write fans out here.
    ///
    /// The VM side of this is `FieldScreenHost::set_ambient_particle_gate`, and
    /// `FieldHostImpl` (`crate::world::vm_hosts`) forwards it straight here,
    /// so a script that raises the gate reaches every live emitter on both
    /// hosts. The global's only readers are that emitter and the field render
    /// pass's particle-table stage at `0x80026EBC`; neither touches pad state,
    /// which is why the hook is named for ambience rather than for input.
    pub fn set_ambient_particles_enabled(&mut self, on: bool) {
        for el in self.cutscene.elements.iter_mut() {
            let ElementKind::AmbientEmitter { scene, .. } = &mut el.kind;
            scene.enabled = on;
        }
        // The same word gates the render pass's pool walk (`0x80026EBC`), so
        // the pool keeps its own copy for `World::fog_render_step`.
        self.fog.gate = on;
    }

    /// Note where the player's tick left him on this game frame, which is
    /// where retail's pins the follow focus, on a field and on the overworld
    /// alike.
    // REF: FUN_801D1344, FUN_801DB510
    pub(crate) fn note_player_pin(&mut self) {
        if !self.clock.game_tick_fired {
            return;
        }
        self.locomotion.player_pos_at_tick = self
            .player_actor_slot
            .and_then(|s| self.actors.get(usize::from(s)))
            .map(|a| {
                let st = &a.move_state;
                [st.world_x, st.world_y, st.world_z].map(i32::from)
            });
        self.locomotion.player_pins = [
            self.locomotion.player_pins[1],
            self.locomotion.player_pos_at_tick,
        ];
    }

    /// Stand both pins on the player where he is now: a film's write of his
    /// position that landed behind his tick, which no focus pin has read.
    pub fn seat_player_pin_behind_tick(&mut self) {
        let at = self.fog_player_world_pos();
        self.locomotion.player_pins = [Some(at); 2];
    }

    /// How far the player's walk of this pass, from `before`, carries the
    /// follow camera's stored focus. The port's camera ticks behind the world,
    /// so the focus the world holds is the last pass's; retail's player tick
    /// pins it (`FUN_801DB510`) before the nodes behind him run. An axis the
    /// focus does not stand on him - a scripted shot - holds.
    ///
    /// A record that moves him runs behind his tick, so its move is not in the
    /// focus before the next pass's pin: `dohaty`'s wall climb crosses a tile
    /// edge on such a move, and every fog sheet it spawned behind it stood a
    /// tile short of retail's.
    pub(crate) fn follow_focus_step(&self, before: [i32; 3]) -> [i32; 2] {
        let Some(view) = self.npcs.cull_view.as_ref() else {
            return [0; 2];
        };
        let (last, now) = match (
            self.locomotion.player_pos_at_tick,
            self.locomotion.player_pins,
        ) {
            (Some(now), [Some(last), _]) => (last, now),
            (Some(now), _) => (before, now),
            _ => (before, self.fog_player_world_pos()),
        };
        // The pin ends on the edge clamp (`FUN_801DAA50`): a player carried
        // past a region's edge leaves the focus on it. `dohaty` stands him at
        // `(3008, 5440)` with the focus at `(3008, 8128)`.
        let attrs = &self.terrain.region_attributes;
        let pin = |at: [i32; 3], attr_box| {
            legaia_engine_field::camera_zone::clamp_focus(
                [-at[0], -at[2]],
                0,
                attrs.kind != 0,
                attr_box,
                view.window,
                self.party.scene_save_allowed,
                self.camera.script_focus,
            )
        };
        let was = [
            pin(last, view.attr_box),
            pin(before, view.attr_box),
            [-before[0], -before[2]],
        ];
        let to = pin(now, attrs.box_bytes);
        [0, 1].map(|f| {
            let stood = view.focus_stored[f];
            if was.iter().any(|w| w[f] == stood) {
                to[f] - stood
            } else {
                0
            }
        })
    }

    /// [`Self::follow_focus_step`] with the camera snaps of this pass on it
    /// ([`Self::with_snapped_focus`]): how far the stored focus stands off the
    /// last published view's.
    fn element_focus_step(&self, before: [i32; 3]) -> [i32; 2] {
        self.with_snapped_focus(self.follow_focus_step(before))
    }

    /// `step` with the camera snaps of this pass so far on it (op `0x45` with
    /// a zero trigger, which `FUN_801DE084` writes straight into the globals).
    /// The emitter's node stands behind the system channel's, so it centres on
    /// the focus the snap left: `urudre2_jette` raises the particle gate and
    /// cuts from `(-14144, -9792)` to `(-3904, -4032)` in one pass, and
    /// retail's emitter seats its eleven sheets about the second. The parts
    /// walk behind the records too, and read their cuts as well.
    ///
    /// REF: FUN_801DE084, FUN_801D6058
    pub(crate) fn with_snapped_focus(&self, mut step: [i32; 2]) -> [i32; 2] {
        let Some(view) = self.npcs.cull_view.as_ref() else {
            return step;
        };
        for ev in &self.pending_field_events {
            if let FieldEvent::CameraConfigure {
                params,
                apply_trigger: 0,
                ..
            } = ev
            {
                for p in params {
                    let to = i32::from(p.value as i16);
                    match p.slot {
                        6 => step[0] = to - view.focus_stored[0],
                        8 => step[1] = to - view.focus_stored[1],
                        _ => {}
                    }
                }
            }
        }
        step
    }

    /// The visible-tile window op `0x46` stored on this pass, which the camera
    /// publishes with the next one.
    fn element_window(&self) -> Option<[i8; 4]> {
        self.pending_field_events
            .iter()
            .rev()
            .find_map(|ev| match *ev {
                FieldEvent::ViewWindowLong { b1, b2, b3, b4 } => {
                    Some([b1, b2, b3, b4].map(|b| b as i8))
                }
                FieldEvent::ViewWindowShort { r, g, b, packed } => {
                    Some([r, g, b, packed].map(|b| b as i8))
                }
                _ => None,
            })
    }

    /// Whether a record's context stands behind the emitter's node. The port
    /// steps the records ahead of the system channel, so the emitter's pass
    /// then goes ahead of them. A record the load's install slice spawned
    /// ([`CutsceneTimeline::ahead_of_emitter`]) was linked before the field
    /// init seats the emitter, and its camera cuts are in the globals the
    /// emitter reads on the same pass: `station3`'s arrival record cuts at
    /// vsync `2153` of its film and retail's three puffs of that pass stand
    /// about the new focus.
    ///
    /// [`CutsceneTimeline::ahead_of_emitter`]: legaia_engine_field::cutscene_timeline::CutsceneTimeline::ahead_of_emitter
    ///
    /// REF: FUN_801D6704, FUN_8003AEB0, FUN_801D6058
    pub(crate) fn records_behind_emitter_live(&self) -> bool {
        self.cutscene
            .timeline
            .iter()
            .chain(&self.field_vm.helper_contexts)
            .any(|tl| !tl.is_done() && !tl.ahead_of_emitter)
    }

    /// The element pass, where the tick owes one, on the inputs the nodes ahead
    /// of the emitter's left. The list walk runs the player's tick
    /// (`FUN_801D1344`), the system channel's with the scene script
    /// (`FUN_801DA51C`), the emitter (`FUN_801D6058`), and then the record
    /// contexts, the ambient parts and the placements. `before` is where the
    /// player stood when his tick began. An arrival's first script slice moves
    /// him off the door, widens the window and raises the gate, and the emitter
    /// of that same pass reads all three (`rikuroa2` from `rikuroa`: focus
    /// `(1600, 3584)` and window `(-7, -9, 11, 21)` in the pass that sets them).
    ///
    /// REF: FUN_801D6058, FUN_801D1344, FUN_801DA51C
    pub(crate) fn step_owed_element_pass(&mut self, before: [i32; 3]) {
        if !std::mem::take(&mut self.cutscene.element_pass_owed) {
            return;
        }
        if self.cutscene.program_ahead_of_emitter {
            self.step_owed_program_pass();
        }
        self.cutscene.element_focus_step = self.element_focus_step(before);
        if let Some(window) = self.element_window() {
            self.fog.view_window = Some(window);
        }
        let delta = self.clock.display_frame_step.min(u16::from(u8::MAX)) as u8;
        let mut rng = crate::world::WorldRng::new(self.rng_state);
        self.tick_cutscene_elements(delta, || rng.step());
        self.diag_rand_span(self.rng_state, rng.state(), "elements");
        self.rng_state = rng.state();
    }

    /// Run every live element for one frame and return what they asked for.
    ///
    /// `_frame_step` is retail's `DAT_1F800393`. The emitter's scene arm does
    /// not scale by it (it runs its draws once per handler call), so it is
    /// unused today; it stays in the signature beside the other
    /// plain-template passes so a frame-scaled occupant needs no host edit.
    ///
    /// Retired elements are dropped at the end of the pass; an element spawned
    /// *during* it is spliced in rather than overwritten, the same way the
    /// eased-move pass handles a spawn from its own frame.
    pub fn tick_cutscene_elements(&mut self, _frame_step: u8, mut raw_rand: impl FnMut() -> u32) {
        // The emitter and the fog spawner call the BIOS `rand()` (`A(2Fh)`,
        // reached through `FUN_80056798`), which returns the **high** half of
        // its LCG state, `(seed >> 16) & 0x7FFF`. The world stream is a raw
        // 32-bit LCG whose low four bits cycle with period 16, and both
        // routines test exactly those bits (`rand & 0xF`, `rand & 7`,
        // `rand & 0x7F`): fed the raw state, the emitter's burst gate failed
        // on almost every frame and then passed on all 24 draws at once,
        // spawning fifty-odd fog records in one frame - the "pool density
        // above retail" the vell poll measured. Shaping the draw the way the
        // BIOS does restores retail's per-frame spawn statistics.
        let mut rand = move || bios_rand_shape(raw_rand());
        if self.cutscene.elements.is_empty() {
            if !self.cutscene.element_frame.is_empty() {
                self.cutscene.element_frame = ElementFrame::default();
            }
            return;
        }
        let mut frame = ElementFrame::default();
        let mut live = std::mem::take(&mut self.cutscene.elements);
        // The fog pool the ambient emitter spawns into (`FUN_801D629C`),
        // borrowed apart from the element list for the spawn closure. Its
        // inputs are the walk-region box the spawner clips against
        // (`0x1F800384..87`) and the camera translation the emitter's scene
        // arm centres its bursts on: `-(_DAT_80089118 >> 7)` and
        // `-(_DAT_80089120 >> 7)` (`0x801D6194..0x801D61B0`), the negated
        // focus words whatever camera wrote them. Under the follow camera
        // that is the player; under a scripted shot it is the shot's focus,
        // and `taiku2_field_door_hop`'s door cut stands it `(6802, 2514)`
        // with the player at `(6976, 2112)`. The pair the cull view carries
        // is those words; before the first compose publishes one, the
        // player stands in.
        let [player_x, _, player_z] = self.fog_player_world_pos();
        let centre = self
            .npcs
            .cull_view
            .as_ref()
            .map_or([-player_x, -player_z], |v| {
                let step = self.cutscene.element_focus_step;
                [v.focus_stored[0] + step[0], v.focus_stored[1] + step[1]]
            });
        let fog = &mut self.fog;
        // `_DAT_1F800394 & 1`, the overworld bit: the emitter's dense profile
        // and the spawner's overworld arm both key on it.
        let overworld = self.mode == SceneMode::WorldMap;
        fog.overworld = overworld;
        fog.curve_bias = self.world_map.curve_bias;
        let window = self.terrain.region_attributes.box_bytes;
        let trig = legaia_engine_system::rotation_lut::retail_rotation_lut();
        for el in live.iter_mut() {
            match &mut el.kind {
                // The emitter's handler (`FUN_801D6058`) is field-overlay code
                // (PROT 0897, slot A at `0x801CE818`), and battle loads PROT
                // 0898 over the same window: nothing runs it during a fight.
                // It is parked, not retired - the field it belongs to comes
                // back after the battle, and a return from battle is not the
                // cold entry that would spawn a fresh one. Stepping it here
                // drew the world `rand()` stream once a frame for the whole
                // fight whenever the scene's script had raised the gate.
                ElementKind::AmbientEmitter { .. } if self.mode == SceneMode::Battle => {}
                ElementKind::AmbientEmitter { emitter, scene } => {
                    scene.dense = overworld;
                    // The burst span is the live visible-tile window, read
                    // afresh every frame (`lb` of `0x1F8003E8..EB`): on the
                    // overworld a region record widens it to reach well
                    // ahead of the player, which is where retail's fog sits.
                    if let Some([x_min, y_min, x_max, y_max]) = fog.view_window {
                        scene.span = legaia_engine_field::ambient_emitter::SceneSpan {
                            x_min,
                            y_min,
                            x_max,
                            y_max,
                        };
                    }
                    [scene.camera_x, scene.camera_y] = centre;
                    let legaia_engine_field::ambient_emitter::SceneSpan {
                        x_min,
                        y_min,
                        x_max,
                        y_max,
                    } = scene.span;
                    let span = [x_min, y_min, x_max, y_max];
                    fog.spawn_cycles = 0;
                    let before = frame.particles.len();
                    let bursts = emitter.step_with(scene, &mut rand, |p, rand| {
                        if fog.spawn(p.x, p.y, window, trig, rand) {
                            fog.spawn_beside([p.x, p.y], span, window, trig);
                        }
                        frame.particles.push(p);
                    });
                    if scene.enabled && emitter.state == AMBIENT_EMITTER_SCENE_ARM {
                        let puffs = (frame.particles.len() - before) as u32;
                        frame.emitter_cycles = Some(
                            AmbientEmitter::scene_cycles(scene.dense, bursts, puffs)
                                + fog.spawn_cycles,
                        );
                    }
                }
            }
        }
        let before = live.len();
        live.retain(|el| !el.done);
        frame.retired = before - live.len();
        live.append(&mut self.cutscene.elements);
        self.cutscene.elements = live;
        self.cutscene.element_frame = frame;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_mode::mode::SceneMode;

    fn world() -> World {
        let mut w = World::new();
        w.mode = SceneMode::Field;
        w.clock.display_frame_step = 1;
        w
    }

    #[test]
    fn a_cold_field_entry_installs_exactly_one_emitter_with_the_gate_clear() {
        use legaia_engine_field::ambient_emitter::SceneSpan;
        use legaia_engine_system::mode_entry_init::{FIELD_DEFAULT_VIEW_WINDOW, FieldEntryMode};
        let (x_min, y_min, x_max, y_max) = FIELD_DEFAULT_VIEW_WINDOW;
        let span = SceneSpan {
            x_min,
            y_min,
            x_max,
            y_max,
        };
        let mut w = world();
        // A warp entry (`_DAT_8007B8B8 == 2`) reaches no spawn at all.
        w.install_field_scene_elements(FieldEntryMode::Warp, span);
        assert!(w.cutscene.elements.is_empty());

        // A cold entry installs one, gate clear, so it emits nothing.
        w.install_field_scene_elements(FieldEntryMode::Cold, span);
        assert_eq!(w.cutscene.elements.len(), 1);
        let mut seed = 0x1234_5678u32;
        let mut rand = || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            seed >> 8
        };
        let mut total = 0;
        for _ in 0..64 {
            w.tick_cutscene_elements(1, &mut rand);
            total += w.cutscene.element_frame.particles.len();
        }
        assert_eq!(total, 0, "the gate is clear until a script raises it");

        // The script raises it and the same element starts emitting.
        w.set_ambient_particles_enabled(true);
        for _ in 0..64 {
            w.tick_cutscene_elements(1, &mut rand);
            total += w.cutscene.element_frame.particles.len();
        }
        assert!(total > 0, "the gate must let the scene arm emit");

        // A second cold entry replaces rather than stacks, and the last
        // scene's emitter run goes with its emitter.
        assert!(w.cutscene.element_frame.emitter_cycles.is_some());
        w.install_field_scene_elements(FieldEntryMode::Cold, span);
        assert_eq!(w.cutscene.elements.len(), 1);
        assert_eq!(w.cutscene.element_frame, ElementFrame::default());
    }

    /// The emitter's focus is the pin of this pass's player tick, clamped at
    /// the region's edge. A record's move of the pass before is in it, though
    /// the frame opened on the spot that move left.
    #[test]
    fn the_emitters_focus_follows_the_players_tick() {
        let mut w = world();
        w.terrain.region_attributes = legaia_engine_field::field_regions::RegionAttributes {
            box_bytes: [0, 0, 127, 127],
            kind: 1,
        };
        w.npcs.cull_view = Some(legaia_engine_field::camera::FieldCullView {
            focus_stored: [-9000, -13952],
            attr_box: [0, 0, 127, 127],
            window: [-8, -6, 8, 12],
        });
        // The last tick left him at 13952, a record carried him to 13960, and
        // this tick left him there.
        w.locomotion.player_pins = [Some([9000, 0, 13952]), Some([9000, 0, 13960])];
        w.locomotion.player_pos_at_tick = Some([9000, 0, 13960]);
        assert_eq!(w.follow_focus_step([9000, 0, 13960]), [0, -8]);
        // Carried to the map's near edge, the focus stops at the clamp.
        w.locomotion.player_pins[1] = Some([9000, 0, 64]);
        w.locomotion.player_pos_at_tick = Some([9000, 0, 64]);
        let z = -13952 + w.follow_focus_step([9000, 0, 13960])[1];
        assert_eq!(z, (4 - 6) * 128);
        // A scripted shot's focus is not his to carry.
        w.npcs.cull_view.as_mut().unwrap().focus_stored = [-400, -500];
        assert_eq!(w.follow_focus_step([9000, 0, 13960]), [0, 0]);
    }

    /// Only a record spawned behind the emitter's node sends its pass ahead of
    /// the records: one the load spawned runs first.
    #[test]
    fn a_record_the_load_spawned_runs_ahead_of_the_emitter() {
        use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
        let mut w = world();
        assert!(!w.records_behind_emitter_live());
        let mut tl = CutsceneTimeline::new(vec![0x21], 0);
        tl.ahead_of_emitter = true;
        w.field_vm.helper_contexts.push(tl);
        assert!(!w.records_behind_emitter_live());
        w.field_vm
            .helper_contexts
            .push(CutsceneTimeline::new(vec![0x21], 0));
        assert!(w.records_behind_emitter_live());
    }

    /// The focus a snap of this pass leaves is the emitter's; a glide's and
    /// an absent slot's stay where the view has them.
    #[test]
    fn a_camera_snap_moves_the_emitters_focus_on_its_own_pass() {
        use legaia_engine_field::field_events::FieldEvent;
        use legaia_engine_vm::field::CameraParam;
        let mut w = world();
        assert_eq!(w.element_focus_step([0; 3]), [0, 0], "no view, no step");
        w.npcs.cull_view = Some(legaia_engine_field::camera::FieldCullView {
            focus_stored: [-14144, -9792],
            attr_box: [0, 0, 127, 127],
            window: [-8, -6, 8, 12],
        });
        let beat = |slot, value: i16, apply_trigger| FieldEvent::CameraConfigure {
            params: vec![CameraParam {
                slot,
                value: value as u16,
            }],
            apply_trigger,
            mode: 0,
        };
        w.pending_field_events = vec![beat(8, -100, 30)];
        assert_eq!(
            w.element_focus_step([0; 3]),
            [0, 0],
            "a glide has not moved it"
        );
        w.pending_field_events = vec![beat(6, -3904, 0)];
        assert_eq!(w.element_focus_step([0; 3]), [10240, 0]);
        assert_eq!(w.element_window(), None);
        let window = |b1| FieldEvent::ViewWindowLong {
            b1,
            b2: 0xF7,
            b3: 11,
            b4: 21,
        };
        w.pending_field_events = vec![window(0xF8), window(0xF9)];
        assert_eq!(w.element_window(), Some([-7, -9, 11, 21]), "the last one");
    }

    #[test]
    fn a_battle_parks_the_ambient_emitter_without_drawing_rand() {
        let mut w = world();
        w.spawn_ambient_emitter(AmbientScene {
            enabled: true,
            dense: false,
            span: legaia_engine_field::ambient_emitter::SceneSpan {
                x_min: -100,
                x_max: 100,
                y_min: -60,
                y_max: 60,
            },
            camera_x: 0,
            camera_y: 0,
        });
        w.mode = SceneMode::Battle;
        let mut draws = 0u32;
        for _ in 0..64 {
            w.tick_cutscene_elements(1, || {
                draws += 1;
                0
            });
        }
        assert_eq!(draws, 0, "field-overlay code does not run in a fight");
        assert_eq!(w.cutscene.elements.len(), 1, "parked, not retired");
        w.mode = SceneMode::Field;
        w.tick_cutscene_elements(1, || {
            draws += 1;
            0
        });
        assert!(draws > 0, "the field it belongs to resumes it");
    }

    #[test]
    fn the_ambient_emitter_runs_on_the_channel_and_stays_in_its_span() {
        let mut w = world();
        let scene = AmbientScene {
            enabled: true,
            dense: false,
            span: legaia_engine_field::ambient_emitter::SceneSpan {
                x_min: -100,
                x_max: 100,
                y_min: -60,
                y_max: 60,
            },
            camera_x: 0,
            camera_y: 0,
        };
        w.spawn_ambient_emitter(scene);
        let mut seed = 0x1234_5678u32;
        let mut rand = || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            seed >> 8
        };
        let mut total = 0;
        for _ in 0..64 {
            w.tick_cutscene_elements(1, &mut rand);
            total += w.cutscene.element_frame.particles.len();
        }
        assert!(total > 0, "the scene arm must emit something in 64 frames");
        // The emitter never retires itself - it is a scene ambience, not a
        // one-shot - so it must still be on the channel.
        assert_eq!(w.cutscene.elements.len(), 1);
    }

    #[test]
    fn the_emitter_steps_once_per_game_tick_on_the_world_tick() {
        let mut w = world();
        w.clock.frame_step = 2;
        w.spawn_ambient_emitter(AmbientScene {
            enabled: true,
            ..Default::default()
        });
        let mut changed = 0;
        for _ in 0..8 {
            let before = w.rng_state;
            let _ = w.tick();
            changed += u32::from(w.rng_state != before);
        }
        assert_eq!(changed, 4, "one emitter pass per two-vsync game tick");
    }

    #[test]
    fn the_emitter_does_not_step_during_the_battle_intro() {
        use legaia_engine_battle::encounter::{
            EncounterRoll, EncounterSession, EncounterTable, EncounterTracker,
        };
        let mut w = world();
        w.clock.frame_step = 2;
        w.spawn_ambient_emitter(AmbientScene {
            enabled: true,
            ..Default::default()
        });
        let mut session = EncounterSession::new(EncounterTracker::new(EncounterTable::default()));
        session.transition_frames = 100;
        session.trigger_with(EncounterRoll {
            formation_id: 3,
            row_index: 0,
            roll_q8: 0,
        });
        w.set_encounter_session(Some(session));
        // The only draws in the window are the init's own seeder's
        // (`intro_seeder_draws`), all on the transition's first frame.
        let choice = legaia_render_kernels::battle_intro_styles::select_intro_style(
            &w.battle_intro_style_inputs(3),
        );
        let mut expect = w.rng_state;
        for _ in 0..legaia_render_kernels::battle_intro_styles::intro_seeder_draws(
            choice.style,
            choice.sub_style,
        ) {
            expect = legaia_engine_system::rand::world_lcg_step(expect);
        }
        for _ in 0..8 {
            let _ = w.tick();
        }
        assert_eq!(w.rng_state, expect, "the intro's init dropped the emitter");
    }

    #[test]
    fn an_empty_channel_publishes_an_empty_frame() {
        let mut w = world();
        w.tick_cutscene_elements(1, || 0);
        assert!(w.cutscene.element_frame.is_empty());
    }
}

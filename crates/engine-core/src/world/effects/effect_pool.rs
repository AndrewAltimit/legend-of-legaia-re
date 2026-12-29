//! The effect-bundle pool: per-frame tick, the marker / sprite / model / ribbon
//! / kind-4 draw projections, and the spawn entry points.

use super::*;

/// Fixed lifetime (frames) of the dev-spawned [`DebugEffect`] entries -
/// engine-side visualization aids, not a retail cadence (retail effects
/// retire when their spawn records + child animations drain through
/// `Pool::tick_retail`).
pub const DEBUG_EFFECT_LIFETIME_FRAMES: u32 = 30;

/// Cap on simultaneous [`DebugEffect`] entries (mirrors the pool's 32
/// master slots so the debug exerciser degrades the same way).
pub const MAX_DEBUG_EFFECTS: usize = 32;

/// One live effect-pool child as a captured state holds it (pool
/// `_DAT_8007BD30 + 0x10 + slot * 0x20`): the pack0 batch it animates, its
/// frame cursor and 5.3 wait, its `rand() % 4` mirror bits and its 16.8
/// position and velocity. Installed by
/// [`World::install_effect_child_snapshot`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EffectChildSeed {
    pub anim_id: u16,
    pub frame_count: u8,
    pub frame_cursor: u8,
    pub wait: u8,
    pub mirror: u8,
    pub pos: [i32; 3],
    pub velocity: [i16; 3],
}

/// One live effect-pool master as a captured state holds it (pool
/// `_DAT_8007BD30 + 0x1010 + slot * 0x1C`): the effect id its script pointer
/// `+0x18` names, its record count, flags, spawn cursor and 5.3 wait, its
/// angle and 16.8 origin, and - for a `flags & 1` id - the planar legs the
/// spawn API scribbled into the resident script's records. Installed by
/// [`World::install_effect_master_snapshot`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EffectMasterSeed {
    pub ui_id: u8,
    pub child_count: u8,
    pub flags: u8,
    pub spawn_cursor: u8,
    pub wait: u8,
    pub angle: u16,
    pub pos: [i32; 3],
    pub legs: Vec<(i16, i16)>,
}

thread_local! {
    /// The draw pass's copy of the scratch block
    /// ([`World::active_effect_kind4_draws`]), whose pools outlive the frame.
    static KIND4_DRAW_SCRATCH: std::cell::RefCell<
        legaia_engine_effects::effect_default_arm::DefaultArmScratch,
    > = std::cell::RefCell::new(Default::default());
}

impl World {
    /// Stand the effect pool's masters where a captured state's stood
    /// (`Pool::install_master_snapshot`): a master the state caught
    /// mid-release spawned before it, so a replay from the state owes its
    /// remaining children to the walker, which seeds them with no call of
    /// the spawn API.
    pub fn install_effect_master_snapshot(&mut self, seeds: &[EffectMasterSeed]) {
        let masters: Vec<legaia_engine_vm::effect_vm::MasterSlot> = seeds
            .iter()
            .map(|s| legaia_engine_vm::effect_vm::MasterSlot {
                child_count: s.child_count,
                flags: s.flags,
                spawn_cursor: s.spawn_cursor,
                state: s.wait,
                angle: s.angle & 0x0FFF,
                pos_x: s.pos[0],
                pos_y: s.pos[1],
                pos_z: s.pos[2],
                script_offset: u32::from(s.spawn_cursor) * 14,
                ui_id: s.ui_id,
                ..Default::default()
            })
            .collect();
        let legs: Vec<(u8, Vec<(i16, i16)>)> = seeds
            .iter()
            .filter(|s| s.flags & 1 != 0 && !s.legs.is_empty())
            .map(|s| (s.ui_id, s.legs.clone()))
            .collect();
        self.effect_pool.install_master_snapshot(&masters, &legs);
    }

    /// Stand the effect pool's children where a captured state's stood
    /// (`Pool::install_child_snapshot`): the capture harness's seat for the
    /// 2D billboards, whose placement - a burning body's random pose object
    /// and jitter, a master's randomized legs, the mirror bits - is the
    /// `rand()` stream's history since the fight began.
    pub fn install_effect_child_snapshot(&mut self, seeds: &[EffectChildSeed]) {
        let children: Vec<legaia_engine_vm::effect_vm::ChildSlot> = seeds
            .iter()
            .map(|s| legaia_engine_vm::effect_vm::ChildSlot {
                frame_count: s.frame_count,
                mirror: s.mirror,
                frame_cursor: s.frame_cursor,
                wait: s.wait,
                velocity: s.velocity,
                pos: s.pos,
                anim_id: s.anim_id,
            })
            .collect();
        self.effect_pool.install_child_snapshot(&children);
    }

    /// Stand the pool on a state's children and masters `sweeps` walker
    /// sweeps on: the opening of a spell film, whose recording begins on the
    /// cast's begin and not on the state. A cast film's seat; the world's
    /// `rand()` stream is left where it stood.
    pub fn seat_film_effect_pool(
        &mut self,
        children: &[EffectChildSeed],
        masters: &[EffectMasterSeed],
        sweeps: u8,
    ) {
        self.install_effect_child_snapshot(children);
        self.install_effect_master_snapshot(masters);
        let word = self.rng_state;
        for _ in 0..sweeps {
            self.with_effect_pool(|pool, host, catalog| pool.tick_retail(host, catalog, 1));
        }
        self.rng_state = word;
    }

    /// Whether the pool's spawn API and walker run this frame. Both entries
    /// open on the same two tests (`0x801DFDF0..0x801DFE30`,
    /// `0x801E0080..0x801E00C4`): the pool-ready byte `0x8007BD58` and the
    /// battle-end byte `DAT_8007BD71 == 0xFF`. Once the wipe or escape
    /// teardown stores `0xFE` there ([`crate::world::World::battle`]'s `end`),
    /// a spawn returns before taking a slot and the walker returns before
    /// either pass - no child steps and none is drawn.
    fn effect_pool_live(&self) -> bool {
        !(self.mode == legaia_engine_mode::mode::SceneMode::Battle && self.battle.end.is_some())
    }

    /// Tick the effect pool - one sweep of the faithful retail walker
    /// (`Pool::tick_retail`, the `FUN_801E0088` pass-1 port): the master
    /// spawn cadence over the catalog's 14-byte pack1 records and the child
    /// anim/motion walk over the 6-byte pack0 frames, on the 5.3 fixed-point
    /// wait counters. One call = one retail logic frame (`frame_skip = 1`);
    /// [`Self::tick`] calls this on the retail-frame sub-clock so effect
    /// cadence tracks retail wall-speed.
    ///
    /// Also ages the engine-side [`Self::debug_effects`] (dev spawns kept
    /// outside the pool) over their fixed budget.
    ///
    /// REF: FUN_801E0088
    pub fn tick_effects(&mut self) {
        if self.effect_pool_live() {
            self.with_effect_pool(|pool, host, catalog| pool.tick_retail(host, catalog, 1));
        }
        self.debug_effects.retain_mut(|d| {
            d.age_frames += 1;
            d.age_frames < DEBUG_EFFECT_LIFETIME_FRAMES
        });
    }

    /// Snapshot every live effect for the renderer: one [`EffectMarker`] per
    /// active master slot (`child_count > 0`) - i.e. per effect still in its
    /// spawn phase - plus one per live [`Self::debug_effects`] entry, with
    /// world position, spawn angle, and a coarse age fraction.
    ///
    /// This is the render-agnostic seam between the effect VM and the host's
    /// draw path. The host drains it each frame after [`Self::tick`] and emits
    /// whatever it can draw; nothing here depends on the renderer. The
    /// faithful per-child view is [`Self::active_effect_sprites`].
    pub fn active_effect_markers(&self) -> Vec<EffectMarker> {
        let lifetime = DEBUG_EFFECT_LIFETIME_FRAMES.max(1) as f32;
        let mut out: Vec<EffectMarker> = self
            .effect_pool
            .master_slots
            .iter()
            .filter(|m| m.child_count > 0)
            .map(|m| EffectMarker {
                // Pool positions are 8.8 fixed-point world units.
                world_pos: [
                    (m.pos_x as f32) / 256.0,
                    (m.pos_y as f32) / 256.0,
                    (m.pos_z as f32) / 256.0,
                ],
                angle: m.angle,
                // `field_14` counts walker calls (a port-side aid); a master
                // only lives through its spawn phase, so normalize against
                // the nominal debug budget for a stable fade.
                age01: ((m.field_14 as f32) / lifetime).clamp(0.0, 1.0),
            })
            .collect();
        out.extend(self.debug_effects.iter().map(|d| EffectMarker {
            world_pos: d.world_pos,
            angle: 0,
            age01: ((d.age_frames as f32) / lifetime).clamp(0.0, 1.0),
        }));
        out
    }

    /// Snapshot every live effect **child sprite** as a faithful billboard -
    /// the textured-quad seam that supersedes [`Self::active_effect_markers`]'
    /// one-cross-per-effect view. A direct mapping of the pool's live child
    /// slots through `Pool::child_billboards` (the `FUN_801E0088` pass-2
    /// port): each child's integrated 16.8 position, its current pack0
    /// frame's atlas rect + `tpage`/`clut`, the pass-2 sprite sizing, the
    /// retail brightness envelope, and the random UV-mirror corner order.
    ///
    /// Returns an empty vector when the catalog is empty (e.g. no disc) or
    /// no children are live, so it degrades cleanly.
    ///
    /// REF: FUN_801E0088
    pub fn active_effect_sprites(&self) -> Vec<EffectSprite> {
        if !self.effect_pool_live() {
            return Vec::new();
        }
        self.effect_pool
            .child_billboards(&self.effect_catalog)
            .into_iter()
            .map(|b| EffectSprite {
                slot: Some(b.slot),
                world_pos: [b.pos[0] as f32, b.pos[1] as f32, b.pos[2] as f32],
                size: [b.world_w.max(1) as f32, b.world_h.max(1) as f32],
                uv: [b.entry.u as u16, b.entry.v as u16],
                uv_size: [b.entry.w as u16, b.entry.h as u16],
                page: b.entry.page,
                clut: b.entry.clut,
                brightness: b.brightness,
                flip_h: b.flip_h,
                flip_v: b.flip_v,
                age01: (b.frame_cursor as f32 / b.frame_count.max(1) as f32).clamp(0.0, 1.0),
            })
            .collect()
    }

    /// Snapshot every live **debug** effect that has a 3D model assigned, for
    /// the `etmd`-model render path. One [`EffectModel`] per
    /// [`Self::debug_effects`] entry whose `model_index` is set. The host
    /// resolves `tmd_index` through [`Self::global_tmd`], builds a VRAM mesh,
    /// and draws it at `world_pos`.
    ///
    /// Distinct from [`Self::active_effect_sprites`] (the 2D billboard seam):
    /// effects like *Tail Fire* render as a small `etmd` mesh textured by the
    /// resident `etim` texels, not a billboard. The production effect-id ->
    /// etmd-model selection is driven by the move/art VM (the
    /// [`Self::spawn_move_fx`] / summon paths); this snapshot only carries the
    /// hand-spawned model exerciser.
    pub fn active_effect_models(&self) -> Vec<EffectModel> {
        let lifetime = DEBUG_EFFECT_LIFETIME_FRAMES.max(1) as f32;
        self.debug_effects
            .iter()
            .filter_map(|d| {
                let tmd_index = d.model_index?;
                Some(EffectModel {
                    tmd_index,
                    world_pos: d.world_pos,
                    angle: 0,
                    age01: ((d.age_frames as f32) / lifetime).clamp(0.0, 1.0),
                })
            })
            .collect()
    }

    /// Dev/visualization helper: seat one synthetic effect carrying a 3D
    /// `etmd` model at `world_pos` (world units), so the model render path
    /// (e.g. *Tail Fire* = `etmd` mesh index 4, textured by `etim`) can be
    /// exercised by hand. `tmd_index` indexes [`Self::global_tmd_pool`]. The
    /// entry ages and retires through [`Self::tick_effects`]' fixed debug
    /// budget ([`DEBUG_EFFECT_LIFETIME_FRAMES`]).
    ///
    /// Like [`Self::spawn_debug_effect`], this is **not** a retail code path -
    /// it lives in [`Self::debug_effects`], outside the retail pool, so the
    /// faithful walker never sees it. Returns `false` when the debug list is
    /// at its cap.
    pub fn spawn_debug_effect_model(&mut self, world_pos: [f32; 3], tmd_index: usize) -> bool {
        if self.debug_effects.len() >= MAX_DEBUG_EFFECTS {
            return false;
        }
        self.debug_effects.push(DebugEffect {
            world_pos,
            model_index: Some(tmd_index),
            age_frames: 0,
        });
        true
    }

    /// Whether the scene keyed `key` draws its `0x2000` nodes as ribbons, in
    /// a battle: the emitter `FUN_801CFA48` is battle-overlay code reached by
    /// a direct `jal` from the SCUS render dispatcher (`0x8001B120`), so it
    /// exists only while PROT 0898 holds slot A.
    fn scene_draws_ribbons(key: u32) -> bool {
        key != crate::world::battle::FX_SCENE_MYSTIC && key != crate::world::battle::FX_SCENE_STAGE
    }

    /// Whether the field scene's actor-pool parts - its ambient tree and its
    /// move-VM stagers - are in retail's live actor lists this frame: not
    /// during a battle.
    ///
    /// The mode initialiser `FUN_8001DCF8` runs the per-stage init
    /// `FUN_8001E1B4` (`jal` at `0x8001E020`) on every mode switch, and on
    /// the way into a battle it re-seeds the actor free stack (`jal
    /// 0x800203EC` at `0x8001E324`) and re-pops the seven list sentinels
    /// (`0x8001E32C..0x8001E364`), each left pointing at itself: no field
    /// part is on a list the battle's draw walks. Only the return to the
    /// field skips the re-seed (`bne` at `0x8001E308` on resume word
    /// `0x8007B8B8 == 2`, `beq` at `0x8001E31C` on next mode `2`) and brings
    /// the parked pool back whole, which is why the port keeps the parts
    /// through the battle and only stops drawing them.
    pub fn field_pool_drawn(&self) -> bool {
        self.mode != legaia_engine_mode::mode::SceneMode::Battle
    }

    /// Whether the field's actor lists are the ones the frame walks: not
    /// while a fight or a minigame other than the dance hall (which seats a
    /// tree of its own) has re-seeded them (`FUN_8001E1B4`,
    /// `0x8001E324..0x8001E364`). The parked pool comes back whole on the
    /// return (`0x8001E308` / `0x8001E31C`), so a field-list handler stands
    /// still until then. The overworld's map display walks no list either:
    /// its handler `FUN_80025F2C` calls the render tick with `a0 = 0`.
    ///
    /// REF: FUN_8001E1B4, FUN_80025F2C
    pub fn field_lists_walk(&self) -> bool {
        self.field_pool_drawn()
            && !(self.in_minigame() && self.mode != legaia_engine_mode::mode::SceneMode::Dance)
            && self.world_map.map_display.is_none()
    }

    /// The battle frame's draw takes its `rand()` words from the game's one
    /// stream: each jittered default-arm ring (`FUN_80028158` shapes `4` /
    /// `5`, three words a column) draws as the render pass reaches it, after
    /// the frame's tick passes. Ozma's closing arms build dozens of them a
    /// frame (`0x800289FC` / `0x80028A80` / `0x80028AAC`, about 24 words a
    /// vsync in a retail watch of the seed word `0x80009010`). Each such part
    /// keeps the stream's word as its draw seed and the stream steps past its
    /// draws, so the ring's spikes change frame to frame on retail's words
    /// and every later deal (a `--rand-track` pass included) stands where
    /// retail's does.
    ///
    /// PORT: FUN_80028158 (the jittered rings' `jal 0x80056798`, drawn on the
    /// world stream)
    pub(in crate::world) fn deal_battle_draw_rands(&mut self) {
        let mut state = self.rng_state;
        let mut next = |n: u32| {
            let seed = state;
            for _ in 0..n {
                state = legaia_engine_system::rand::world_lcg_step(state);
            }
            seed
        };
        // The summon's own parts are dealt behind their part tick
        // (`Self::deal_summon_draw_rands`).
        for scene in self
            .casting
            .active_move_fx
            .iter_mut()
            .chain(self.casting.active_action_fx.iter_mut())
            .chain(self.casting.mystic_shield_fx.iter_mut())
            .chain(self.casting.stage_fx.iter_mut())
        {
            scene.deal_draw_rands(&mut next);
        }
        self.diag_rand_span(self.rng_state, state, "effect_pool:306");
        self.rng_state = state;
    }

    /// Deal the frame's draw-time `rand()` words again from stream word
    /// `seed`: a capture's displayed frame built its jittered rings on the
    /// words the stream held at that pass's draw, which a replay's own stream
    /// does not stand on. HARNESS (the retail-compare image channel).
    pub fn seat_battle_draw_rand_seed(&mut self, seed: u32) {
        self.rng_state = seed;
        self.deal_summon_draw_rands();
        self.deal_battle_draw_rands();
    }

    /// Deal the draw's `rand()` words to the summon's parts, behind the part
    /// tick as retail's render passes are (`FUN_80016444` runs the five tick
    /// passes, then the five render ones). Both ends of a part's life read the
    /// order. A part the module seats on this pass draws on it: the ring PROT
    /// 0934's arm 15 seats (`0x801FA170`, 32 columns) takes its `96` words on
    /// that frame (`ra` `0x800289FC` / `0x80028A80` / `0x80028AAC` in a watch
    /// of the seed word). A part whose program halts on this pass does not:
    /// PROT 0923's opening ring raises its kill bit on arm 4's leaving pass
    /// (`+0x10 |= 8` in a `--retail-parts` recording of `0x95`) and that
    /// frame's `144` words are never drawn.
    pub(in crate::world) fn deal_summon_draw_rands(&mut self) {
        if self.mode != legaia_engine_mode::mode::SceneMode::Battle {
            return;
        }
        let Some(scene) = self.casting.active_summon.as_mut() else {
            return;
        };
        let mut state = self.rng_state;
        scene.deal_draw_rands(&mut |n: u32| {
            let seed = state;
            for _ in 0..n {
                state = legaia_engine_system::rand::world_lcg_step(state);
            }
            seed
        });
        self.diag_rand_span(self.rng_state, state, "effect_pool:351");
        self.rng_state = state;
    }

    /// A module arm's streak-ribbon calls draw on the game's one stream
    /// inside the module's tick: `FUN_801E1D98` projects its anchor and, unless
    /// the top-edge test suppresses the ribbon, draws seven words for the
    /// bottom segment and four for each chained one (`jal 0x80056798` at
    /// `0x801E1E94..0x801E2054`, `0x801E2134..0x801E2218`). Ozma's arms 5..9
    /// call it eight times a pass ahead of their two rumble words
    /// (`0x801F6EE4`, then `0x801F6F10` / `0x801F6F40`), about a hundred words
    /// a frame in a retail watch of the seed word `0x80009010`.
    ///
    /// Each call keeps the stream's word as its seed
    /// (`BattleState::cast_ribbon_seeds`) and the stream steps past the draws
    /// the ribbon makes through the camera the pass holds, so the bolts are
    /// retail's words and every later deal of the pass stands where retail's
    /// does.
    ///
    /// PORT: FUN_801E1D98 (the module-arm calls' `jal 0x80056798`, drawn on
    /// the world stream)
    pub(in crate::world) fn deal_cast_ribbon_rands(
        &mut self,
        ring: &legaia_engine_cast::cast_module_camera::CastRibbonRing,
    ) {
        let (seeds, quads, links) = self.deal_ribbon_rands(ring);
        self.battle.cast_ribbon_seeds = Some(seeds);
        self.battle.cast_ribbon_quads = Some(quads);
        self.battle.cast_ribbon_links = links;
    }

    /// [`Self::deal_cast_ribbon_rands`] for a homing flight's bolts: the
    /// same `FUN_801E1D98` calls from the flight's slot loop
    /// (`0x801E1284..0x801E12D8`, `0x801E17EC..0x801E1834`), dealt on the
    /// pass that makes them. These are the calls of `ring` from `from` on,
    /// behind the ones already dealt this pass: the slot loop makes one
    /// slot's calls and then that slot's hit before it moves to the next
    /// slot, so a slot's bolts stand behind every draw of an earlier slot's
    /// damage roll (`0x801E0F7C..0x801E1A70`, the loop on `s3`).
    pub(in crate::world) fn deal_flight_ribbon_rands_from(
        &mut self,
        ring: &legaia_engine_cast::cast_module_camera::CastRibbonRing,
        from: u8,
    ) {
        let from = usize::from(from.min(ring.count));
        let mut part = legaia_engine_cast::cast_module_camera::CastRibbonRing {
            points: [[0; 3]; legaia_engine_cast::cast_module_camera::RIBBON_CALLS],
            trail_id: ring.trail_id,
            count: ring.count - from as u8,
        };
        let n = usize::from(part.count);
        part.points[..n].copy_from_slice(&ring.points[from..from + n]);
        let (part_seeds, part_quads, part_links) = self.deal_ribbon_rands(&part);
        let mut seeds = self
            .battle
            .flight_ribbon_seeds
            .take()
            .unwrap_or([0; legaia_engine_cast::cast_module_camera::RIBBON_CALLS]);
        let mut quads = self.battle.flight_ribbon_quads.take().unwrap_or_default();
        quads.truncate(from);
        seeds[from..from + n].copy_from_slice(&part_seeds[..n]);
        self.battle.flight_ribbon_links[from..from + n].copy_from_slice(&part_links[..n]);
        quads.extend(part_quads);
        self.battle.flight_ribbon_seeds = Some(seeds);
        self.battle.flight_ribbon_quads = Some(quads);
    }

    /// The move-FX streak emitter of `FUN_801E09F8`'s phase-1 arm, run where
    /// the pass's counter walk runs and dealt on the game's stream: with slot
    /// `0`'s phase byte `ctx[+0x24E]` at `1` and the counter non-zero before
    /// the walk (`bne v1,v0,0x801E0F78` / `beq v0,zero,0x801E0CF8` at
    /// `0x801E0C04..0x801E0C14`), and only for a record whose `+0x0E` list
    /// byte is `0xFF` (`lbu v1,0xe(v0)` / `bne v1,0xff` at
    /// `0x801E0C54..0x801E0C5C`), the loop of four calls the afterimage or
    /// the ribbon ([`legaia_render_kernels::streak_pass::streak_pass_dealt`]).
    /// Every other record draws no streak at all. The packets land on
    /// `BattleState::move_fx_streak_quads`; the hosts draw them as built.
    ///
    /// The draws were missing from the stream before, and the hosts drew one
    /// ribbon on a private generator, on every move whose effect scene
    /// staged, whatever its list byte.
    ///
    /// PORT: FUN_801E09F8 (`0x801E0BF4..0x801E0CF0`, the phase-1 emitter loop and its gates)
    pub(in crate::world) fn deal_move_fx_streak(&mut self, counter_before: u16) {
        self.battle.move_fx_streak_quads = None;
        let streak = self.casting.move_fx_streak;
        if streak.phase != 1 || counter_before == 0 {
            return;
        }
        let (Some(launch), Some(idx)) = (streak.launch, streak.move_id) else {
            return;
        };
        let Some((list, trail)) = self.tables.move_power.as_ref().and_then(|cat| {
            cat.record_at_index(usize::from(idx))
                .map(|r| (r.raw[0x0E], r.raw[0x0B]))
        }) else {
            return;
        };
        if list != 0xFF {
            return;
        }
        let party = self
            .battle_seat_map()
            .is_party(self.battle_ctx.active_actor);
        let clamp = |v: i32| v.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
        let point = [clamp(launch.0), clamp(launch.1), clamp(launch.2)];
        let view =
            legaia_render_kernels::gte::FieldGteView::from_battle_pose(&self.battle_cam_pose());
        let (quads, state) = legaia_render_kernels::streak_pass::streak_pass_dealt(
            &view,
            point,
            streak.counter_word,
            party,
            trail,
            self.rng_state,
        );
        self.diag_rand_span(self.rng_state, state, "effect_pool:442");
        self.rng_state = state;
        // The emitters hand `AddPrim` their projector's depth for the anchor
        // (`FUN_800195A8`), which the single afterimage lowers by `0x120`.
        let mut anchor = point;
        if quads.len() == 1 {
            anchor[1] = anchor[1].wrapping_add(legaia_render_kernels::afterimage::SCREEN_Y_OFFSET);
        }
        self.battle.move_fx_streak_link =
            legaia_render_kernels::gte::mvmva(&view.rot, view.tr, anchor)[2] as f32;
        self.battle.move_fx_streak_quads = Some(quads);
    }

    /// Gala's tag-`0x67` arm (Heaven's Drop, art record `0x2E`): on every
    /// frame the committed clip's cursor sits in `0xB0..=0xF0`,
    /// `FUN_8004CE2C`'s clip pass calls `FUN_801E1D98(&target[+0x3C], 0xC)`
    /// (`0x8004D1E8..0x8004D248`), so its seven-plus-four-a-segment words
    /// come off the game's stream inside the actor-pool walk, ahead of the
    /// frame's draw. Dealt once a pass, through the battle view the pass
    /// holds, and kept on `BattleState::clip_ribbon_quads` for the hosts to
    /// draw as built. The hosts used to rebuild it at draw time on a private
    /// generator and draw no words.
    ///
    /// PORT: FUN_8004CE2C (`0x8004D1E8..0x8004D248`, the tag-`0x67` ribbon call's draws)
    pub(in crate::world) fn deal_clip_ribbon(&mut self) {
        self.battle.clip_ribbon_quads = None;
        let Some(c) = self.battle.clip_ribbon else {
            return;
        };
        let mut points = [[0i16; 3]; legaia_engine_cast::cast_module_camera::RIBBON_CALLS];
        points[0] = c.seat;
        let ring = legaia_engine_cast::cast_module_camera::CastRibbonRing {
            points,
            trail_id: c.trail_id,
            count: 1,
        };
        // The sweep runs ahead of the frame's camera load, so the GTE still
        // holds the matrix the previous pass drew through: a `--ribbon-trace`
        // recording of Heaven's Drop projects each call through the TR its
        // previous call's pass framed (`BattleState::clip_ribbon_view`).
        let view = self.battle.clip_ribbon_view.unwrap_or_else(|| {
            legaia_render_kernels::gte::FieldGteView::from_battle_pose(&self.battle_cam_pose())
        });
        let (_, mut quads, links) = self.deal_ribbon_rands_through(&ring, &view);
        self.battle.clip_ribbon_quads = quads.pop();
        self.battle.clip_ribbon_link = links[0];
    }

    /// Each ribbon's start word and the packets the call built, the stream
    /// stepped past its draws.
    fn deal_ribbon_rands(
        &mut self,
        ring: &legaia_engine_cast::cast_module_camera::CastRibbonRing,
    ) -> (
        [u32; legaia_engine_cast::cast_module_camera::RIBBON_CALLS],
        Vec<Vec<legaia_render_kernels::afterimage::AfterimageQuad>>,
        [f32; legaia_engine_cast::cast_module_camera::RIBBON_CALLS],
    ) {
        let view =
            legaia_render_kernels::gte::FieldGteView::from_battle_pose(&self.battle_cam_pose());
        self.deal_ribbon_rands_through(ring, &view)
    }

    /// [`Self::deal_ribbon_rands`] through a given view.
    fn deal_ribbon_rands_through(
        &mut self,
        ring: &legaia_engine_cast::cast_module_camera::CastRibbonRing,
        view: &legaia_render_kernels::gte::FieldGteView,
    ) -> (
        [u32; legaia_engine_cast::cast_module_camera::RIBBON_CALLS],
        Vec<Vec<legaia_render_kernels::afterimage::AfterimageQuad>>,
        [f32; legaia_engine_cast::cast_module_camera::RIBBON_CALLS],
    ) {
        let mut seeds = [0u32; legaia_engine_cast::cast_module_camera::RIBBON_CALLS];
        let mut links = [0.0f32; legaia_engine_cast::cast_module_camera::RIBBON_CALLS];
        let mut quads = Vec::with_capacity(usize::from(ring.count));
        for ((seed, link), p) in seeds
            .iter_mut()
            .zip(links.iter_mut())
            .zip(ring.points.iter().take(usize::from(ring.count)))
        {
            *seed = self.rng_state;
            // The anchor's view depth through the view the call projects it
            // under: the entry its segments link at.
            *link = legaia_render_kernels::gte::mvmva(&view.rot, view.tr, *p)[2] as f32;
            let (built, state) = legaia_render_kernels::streak_pass::ribbon_quads_seeded(
                view,
                *p,
                ring.trail_id,
                *seed,
            );
            quads.push(built);
            self.diag_rand_span(self.rng_state, state, "effect_pool:517");
            self.rng_state = state;
        }
        (seeds, quads, links)
    }

    /// This frame's draw-kind-4 geometry - every live node whose model is
    /// its emitter's per-frame output, each composed like a mesh part: the
    /// ribbons ([`legaia_engine_effects::summon::SummonScene::ribbon_draws`],
    /// move-VM op `0x42`, battle only), the `0x4000`
    /// sprite-arm quads ([`legaia_engine_effects::effect_sprite_arm`]) and the default arm's
    /// procedural rings / discs / crowns ([`legaia_engine_effects::effect_default_arm`]) of
    /// the summon, move-FX, effect-script and field ambient parts (the last
    /// not in a battle, [`Self::field_pool_drawn`]). This is the list both
    /// hosts' FX passes draw.
    ///
    /// PORT: FUN_8001ADA4 (case 4's `0x2000` arm, `0x8001B060..0x8001B124`:
    /// the emitter call and the model-list repoint)
    pub fn active_effect_kind4_draws(
        &self,
    ) -> Vec<legaia_engine_effects::effect_ribbon::RibbonDraw> {
        // The default arm's builds share one scratch block, each over what
        // the one before it left (`World::default_arm_scratch`). The draw
        // builds over a copy, kept per thread and refilled in place, so its
        // pools keep their storage from frame to frame.
        let mut scratch = KIND4_DRAW_SCRATCH.with(|c| std::mem::take(&mut *c.borrow_mut()));
        scratch.clone_from(&self.default_arm_scratch);
        let battle = self.mode == legaia_engine_mode::mode::SceneMode::Battle;
        let mut out = Vec::new();
        for (key, scene) in self.battle_fx_scenes() {
            let from = out.len();
            if battle && Self::scene_draws_ribbons(key) {
                out.extend(scene.ribbon_draws_with(&|id| self.shatter_row(id)));
            }
            out.extend(scene.sprite_arm_draws_with(&|id| self.shatter_row(id)));
            out.extend(scene.default_arm_draws_in(
                &|id| self.shatter_row(id),
                &mut scratch,
                battle && Self::scene_draws_ribbons(key),
            ));
            // The dispatcher walks the parts in one list whatever their
            // emitter, and an ordering-table bucket paints the node walked
            // first on top: Jedo's arm-6 sparks and rings (PROT 0931) tie
            // in a bucket, the subtracting spark under the older ring.
            out[from..].sort_by_key(|d| d.node);
            for d in &mut out[from..] {
                d.node = d.node.map(|n| crate::world::battle::fx_node(key, n));
            }
        }
        if self.field_pool_drawn() {
            out.extend(self.ambient_sprite_arm_draws());
            out.extend(self.ambient_default_arm_draws_in(&mut scratch));
        }
        // The fishing venue's ambient ripples: default-arm rings too.
        out.extend(self.minigames.fishing_venue.ripple_draws_in(&mut scratch));
        KIND4_DRAW_SCRATCH.with(|c| *c.borrow_mut() = scratch);
        out
    }

    /// Carry the dispatcher's scratch block past the frame the host drew:
    /// run the default-arm builds of [`Self::active_effect_kind4_draws`], in
    /// its order, over [`Self::default_arm_scratch`] and keep what they leave,
    /// for the next frame's builds to start over. [`Self::tick`] calls it as a
    /// frame that runs begins, while the parts still hold the states drawn.
    ///
    /// PORT: FUN_80028158 (`0x80028E00..0x80028E04`, the stale-UV modes' read
    /// of the block an earlier build left)
    pub fn commit_default_arm_scratch(&mut self) {
        let mut scratch = std::mem::take(&mut self.default_arm_scratch);
        for (key, scene) in self.battle_fx_scenes() {
            scene.default_arm_build_walk(
                &mut scratch,
                self.mode == legaia_engine_mode::mode::SceneMode::Battle
                    && Self::scene_draws_ribbons(key),
            );
        }
        if self.field_pool_drawn() {
            for p in self.ambient.fx.iter().filter(|p| !p.finished) {
                scratch.walk(&p.state, false);
            }
        }
        self.minigames.fishing_venue.ripple_build_walk(&mut scratch);
        self.default_arm_scratch = scratch;
    }

    /// Dev/visualization helper: seat one synthetic marker effect at
    /// `world_pos` (world units) so the effect render bridge can be exercised
    /// by hand. It ages and retires through [`Self::tick_effects`]' fixed
    /// debug budget ([`DEBUG_EFFECT_LIFETIME_FRAMES`]).
    ///
    /// This is **not** a retail code path - it lives in
    /// [`Self::debug_effects`], outside the retail pool, so the faithful
    /// walker never consumes it as a spawn script. The real catalog (PROT
    /// 0873 `efect.dat`) loads at scene entry, so `ui_element` spawns resolve
    /// to real scripts; use [`Self::try_spawn_effect`] for the production
    /// path. Returns `false` when the debug list is at its cap.
    pub fn spawn_debug_effect(&mut self, world_pos: [f32; 3]) -> bool {
        if self.debug_effects.len() >= MAX_DEBUG_EFFECTS {
            return false;
        }
        self.debug_effects.push(DebugEffect {
            world_pos,
            model_index: None,
            age_frames: 0,
        });
        true
    }

    /// Spawn effect `ui_id` at `world_pos` / `angle` via the pool, looking
    /// up the script in `self.effect_catalog`. No-op when the catalog is
    /// empty or the id is out of range. Mirrors the retail pool spawner
    /// `FUN_801DFDF0` as the effect-script walk `FUN_801DEA50` reaches it
    /// ([`Self::route_battle_effect_spawns`]).
    pub fn try_spawn_effect(&mut self, ui_id: u8, world_pos: [i16; 3], angle: u16) {
        self.spawn_effect_caught_up(ui_id, world_pos, angle, 0);
    }

    /// [`Self::try_spawn_effect`] for a spawn retail makes **ahead of** the
    /// frame's walker that the engine seats after it: the new master then
    /// takes the `sweeps` this frame's walker gave every other
    /// ([`legaia_engine_vm::effect_vm::Pool::catch_up_master`]).
    pub(crate) fn spawn_effect_caught_up(
        &mut self,
        ui_id: u8,
        world_pos: [i16; 3],
        angle: u16,
        sweeps: u8,
    ) {
        let again = sweeps > 0 && self.effect_pool.rewind_walk(sweeps);
        let Some(mi) = self.seat_effect_master(ui_id, world_pos, angle) else {
            if again {
                self.with_effect_pool(|pool, host, catalog| pool.rewalk(host, catalog));
            }
            return;
        };
        // The spawner seats an id-`4` / `0x13` trigger ahead of the pool
        // child (`0x801DFE38..0x801DFE80`), and the seat runs the trigger's
        // program and its burst on the spot: the burst's thirty-six draws
        // (`ra` `0x801F3154..0x801F34F0`) come ahead of the walker's draw for
        // the new child (`ra` `0x801E01D4`), which the draw tick makes later
        // in the pass. Caught up first, the walker took the burst's first
        // word and every spark flew off the next one along.
        // PORT: FUN_801DFDF0 (the trigger seat ahead of the pool spawn)
        if !self.casting.pending_burst_triggers.is_empty() {
            self.seat_run_hit_bursts();
        }
        self.with_effect_pool(|pool, host, catalog| {
            if again {
                pool.rewalk(host, catalog);
            } else {
                pool.catch_up_master(host, catalog, mi, sweeps);
            }
        });
    }

    /// Seat effect `ui_id`'s master and draw its children's legs, leaving the
    /// trigger an id `4` / `0x13` queues in `pending_burst_triggers`: the
    /// caller runs its burst ([`Self::seat_run_hit_bursts`]).
    pub(crate) fn seat_effect_master(
        &mut self,
        ui_id: u8,
        world_pos: [i16; 3],
        angle: u16,
    ) -> Option<usize> {
        if !self.effect_pool_live() {
            return None;
        }
        self.diag_fx_spawn(ui_id, world_pos, angle);
        let mut master = None;
        self.with_effect_pool(|pool, host, catalog| {
            master = pool.spawn_by_ui_id(host, ui_id, world_pos, angle, catalog);
        });
        master
    }

    /// Run `walk` with the pool and the catalog out of the world, so the
    /// host's `&mut World` aliases neither; `EffectHostImpl` reaches only the
    /// RNG and the pending-burst queue. The world holds a blank spare pool
    /// for the walk: the swap moves two pointers, where building a blank pool
    /// and moving the real one by value cost a share of every tick.
    fn with_effect_pool(
        &mut self,
        walk: impl FnOnce(&mut Pool, &mut EffectHostImpl<'_>, &vm::effect_vm::EffectCatalog),
    ) {
        let spare = self.effect_pool_spare.take().unwrap_or_default();
        let mut pool = std::mem::replace(&mut self.effect_pool, spare);
        let catalog = std::mem::take(&mut self.effect_catalog);
        let mut host = EffectHostImpl { world: self };
        walk(&mut pool, &mut host, &catalog);
        self.effect_catalog = catalog;
        self.effect_pool_spare = Some(std::mem::replace(&mut self.effect_pool, pool));
    }
}

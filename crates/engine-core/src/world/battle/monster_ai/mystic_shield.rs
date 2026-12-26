//! The Mystic Shield: the up-check, the effect it seats, and its per-frame
//! pose / break tick.

use super::*;

/// The shield's sphere record, `FUN_80021B04`'s `a2` at `0x801F765C` in
/// PROT 0940 (`lui a2,0x8008; addiu a2,a2,-0x79BC`): a default-arm draw-kind-4
/// disc, camera-relative (`+0x52 = 0x380`), textured off page `0x16` / CLUT
/// `0x7940` - the boss texture page the battle loader stages for every
/// monster id above `0xB2` ([`legaia_actor_formats::monster_archive::boss_effect_page`]).
pub const MYSTIC_SHIELD_SPHERE_RECORD: u32 = 0x8007_8644;
/// The break burst `FUN_8004CE2C` seats where the sphere stood
/// (`addiu a2,v0,-0x793C` at `0x8004D5DC`).
pub const MYSTIC_SHIELD_BURST_RECORD: u32 = 0x8007_86C4;
/// The texture scroller (`0x801F7680`, `addiu a2,a2,-0x78E0`): a render-mode-4
/// part rolling the rect `(0x180, 0x100, 0x20, 0xFF)` - the sphere's page.
pub const MYSTIC_SHIELD_SCROLLER_RECORD: u32 = 0x8007_8720;
/// The SCUS-resident records around the shield's, in address order: each
/// record's program is bounded by the next record's start. The last two are
/// the boss-stage arrival's effect trees
/// ([`legaia_engine_battle::battle_stage_module::ARRIVAL_EFFECT_TREES`]).
const SCUS_RECORD_RUN: [u32; 5] = [
    MYSTIC_SHIELD_SPHERE_RECORD,
    MYSTIC_SHIELD_BURST_RECORD,
    MYSTIC_SHIELD_SCROLLER_RECORD,
    legaia_engine_battle::battle_stage_module::ARRIVAL_EFFECT_TREES[0],
    legaia_engine_battle::battle_stage_module::ARRIVAL_EFFECT_TREES[1],
];
/// `SCUS_942.54` is linked at `0x80010000` behind a `0x800`-byte header.
const SCUS_FILE_BIAS: u32 = 0x8000_F800;

/// The cue the break sounds: `FUN_8004FE5C(0x10D, 3)` at `0x8004D660`
/// (`li a0,0x10d` / `li a1,0x3`), the last thing the break arm does after it
/// retires the sphere and clears the shield word.
pub const MYSTIC_SHIELD_BREAK_CUE: u16 = 0x10D;
/// The break cue's category: retail actor-table index `3`, the first monster
/// seat the shield sits on.
const MYSTIC_SHIELD_BREAK_CUE_CATEGORY: u8 = 3;

/// The scale `FUN_80021B04` seats both shield parts at (`li a3,0x1000`).
const SHIELD_SCALE: u16 = 0x1000;

impl World {
    /// The parts of the SCUS-resident move-VM record at `va`, parsed off the
    /// disc's executable ([`crate::world::DiscTables::scus`]).
    pub(in crate::world) fn scus_record_parts(
        &self,
        va: u32,
    ) -> Option<(
        std::sync::Arc<[u8]>,
        Vec<legaia_overlay_images::summon_overlay::SummonPart>,
    )> {
        let scus = self.tables.scus.clone()?;
        let offs: Vec<usize> = SCUS_RECORD_RUN
            .iter()
            .map(|v| (v - SCUS_FILE_BIAS) as usize)
            .collect();
        let off = (va.checked_sub(SCUS_FILE_BIAS)?) as usize;
        let parts: Vec<_> = legaia_overlay_images::summon_overlay::parse_records_at(&scus, &offs)
            .into_iter()
            .filter(|p| p.record_off == off)
            .collect();
        (!parts.is_empty()).then_some((scus, parts))
    }

    /// Raise Cort's Mystic Shield the way PROT 0940's arm 4 does
    /// (`0x801F7640..0x801F7684`): seat the sphere and its texture scroller
    /// on the first monster seat - position its display trio `+0x3C..+0x40`,
    /// rotation `+0x44..+0x48`, scale `0x1000` - and store the sphere as the
    /// shield word `_DAT_8007BD84`.
    ///
    /// The word is raised whether or not the records resolve (a disc-free
    /// battle has no executable to read them from): its damage halve and the
    /// Evil Seru Magic gate do not depend on the visual.
    ///
    /// REF: FUN_801F7240 (arm 4's two `FUN_80021B04` calls and the
    /// `sw v0,-0x427C(v1)` at `0x801F7678`)
    pub fn raise_mystic_shield(&mut self) {
        self.battle.monster_ai_state.flag_bd84 = 1;
        let seat = self
            .engine_slot_for_retail_pool(legaia_engine_cast::cast_module_ticks::FIRST_MONSTER_SEAT)
            .unwrap_or(legaia_engine_cast::cast_module_ticks::FIRST_MONSTER_SEAT);
        let Some((pos, rot)) = self.shield_anchor(usize::from(seat)) else {
            return;
        };
        let mut scene: Option<legaia_engine_effects::summon::SummonScene> = None;
        for va in [MYSTIC_SHIELD_SPHERE_RECORD, MYSTIC_SHIELD_SCROLLER_RECORD] {
            let Some((bytes, parts)) = self.scus_record_parts(va) else {
                return;
            };
            match scene.as_mut() {
                None => {
                    let mut s = legaia_engine_effects::summon::SummonScene::spawn_parts(
                        &parts,
                        &bytes,
                        legaia_engine_effects::summon::EFFECT_MODEL_LIBRARY_BASE,
                        pos,
                    );
                    s.pose_parts(rot, SHIELD_SCALE);
                    s.retail_wait_drain = true;
                    scene = Some(s);
                }
                Some(s) => s.push_parts_scaled(&parts, &bytes, pos, rot, SHIELD_SCALE),
            }
        }
        self.casting.mystic_shield_fx = scene;
    }

    /// [`Self::tick_mystic_shield`] over a seated clip cursor: the sphere on
    /// its seat's pair as the pass before the seated one left it.
    ///
    /// The shield arm copies the seat's trio `+0x3C..+0x43` in the actor pass
    /// (`FUN_8004CE2C`, `0x8004D578..0x8004D5A8`, from the template tick
    /// `FUN_8004DA00`), and the pose decode `FUN_8004998C` stores that trio
    /// only inside the battle draw `FUN_80048A08` (`jal 0x8004998C` at
    /// `0x80048A84`), later in the frame: each pass draws the sphere on the
    /// trio the previous pass's draw decoded. `cort_guilty_cross_mid_cast`'s
    /// RAM shows it, the sphere node's `+0x14` at `(6, -424, 827)` beside
    /// Cort's trio `(4, -423, 829)`. A seat that stands a body on a clip
    /// cursor (the displayed frame's) moves its pair, and the sphere stands
    /// on the pair one pass's cursor advance back; on the seated pair itself
    /// the still drew it a pass ahead of retail's (image `.614`, `.958` a
    /// pass back). A harness seat's settle.
    ///
    /// REF: FUN_8004CE2C (the Mystic Shield arm), FUN_80048A08
    pub(in crate::world) fn settle_mystic_shield_a_pass_back(&mut self) {
        let seat = usize::from(self.party.party_count);
        let vsyncs = self.battle.anim_pass_vsyncs.max(1);
        let back = self
            .casting
            .mystic_shield_fx
            .as_ref()
            .and_then(|_| self.actors.get(seat))
            .and_then(|a| {
                let p = a.battle_animation.as_ref()?;
                let total = (p.frame_count() * 16).max(1) as i32;
                let advance = i32::from(p.pass_advance_sixteenths(a.battle.anim_rate, vsyncs));
                let cursor = (i32::from(p.cursor_sixteenths()) - advance).rem_euclid(total);
                Some(p.pose_at_sixteenths(cursor as u16))
            });
        let Some(back) = back else {
            self.tick_mystic_shield();
            return;
        };
        let shown = self.actors[seat].pose_frame.replace(back);
        self.refresh_battle_body_pairs_where(|i| i == seat);
        self.tick_mystic_shield();
        self.actors[seat].pose_frame = shown;
        self.refresh_battle_body_pairs();
    }

    /// The display trio `+0x3C..+0x40` and the rotation `+0x44..+0x48` of
    /// battle seat `slot`, as the shield's spawn and pose copies read them.
    fn shield_anchor(&self, slot: usize) -> Option<([i16; 3], [i16; 3])> {
        let p = self.battle_display_trio(slot)?;
        let a = self.actors.get(slot)?;
        Some((
            [p[0] as i16, p[1] as i16, p[2] as i16],
            [0, a.battle.facing_angle as i16, 0],
        ))
    }

    /// Dohati's per-frame arm of the actor pass `FUN_8004CE2C`
    /// (`0x8004D43C..0x8004D530`): with the formation lead `0x8A`, the first
    /// monster seat's gauge is clamped and its scale, size class and radius
    /// follow the gauge ([`dohati_growth`]).
    ///
    /// [`dohati_growth`]: legaia_engine_battle_vm::battle_impact_fx::dohati_growth
    ///
    /// PORT: FUN_8004CE2C (the Dohati arm, `0x8004D43C..0x8004D530`)
    pub(in crate::world) fn tick_dohati_growth(&mut self) {
        use legaia_engine_battle_vm::battle_impact_fx as fx;
        if self.battle_first_monster_byte() != fx::DOHATI_MONSTER_ID {
            return;
        }
        let action_state = self.battle_ctx.action_state;
        let slot = usize::from(self.party.party_count);
        let Some(a) = self.actors.get_mut(slot) else {
            return;
        };
        a.battle.spirit_gauge = a.battle.spirit_gauge.min(fx::DOHATI_GAUGE_CLAMP);
        let Some(g) = fx::dohati_growth(a.battle.spirit_gauge, action_state) else {
            return;
        };
        a.battle.render_scale = Some(g.render_scale);
        a.battle.render_radius = Some(g.radius);
        if let Some(def) = self
            .tables
            .monster_catalog
            .get_mut(u16::from(fx::DOHATI_MONSTER_ID))
        {
            def.size_class = g.size_class;
        }
    }

    /// The shield's per-frame arm of the actor pass `FUN_8004CE2C`
    /// (`0x8004D534..0x8004D674`).
    ///
    /// Retail's gates, in order: the first formation id `gp[+0x9F4]`
    /// (`0x8007BD0C`) is `0xB4` and the shield word is non-null. Then, while
    /// the first monster seat's colour word `+0x04` is non-zero, the sphere is
    /// drawn (`+0x56 = 4`), takes the seat's render scale (`+0x22C -> +0x72`)
    /// and its display trio (`+0x3C..+0x43` copied over the node's
    /// `+0x14..+0x1B`); a zero colour word hides it (`sh zero,0x56(v1)` at
    /// `0x8004D670`) and skips the break test.
    ///
    /// The break: once the seat's HP `+0x14C` has fallen to `+0x14E >> 1` or
    /// below (`srl` / `sltu` at `0x8004D5CC..0x8004D5D4`), it restores the
    /// reaction run the shield's arm 4 blanked (`+0x1EF = 3`, `+0x1F0 = 2`,
    /// `+0x1F1 = 4`, `+0x1F2 = 5`; the entries his record's tags give, which
    /// [`World::battle_reaction_map`] reads again once the word is clear), seats the burst `0x800786C4` on the
    /// sphere's position and rotation, retires the sphere (`+0x10 |= 8`) and
    /// clears the word (`sw zero` at `0x8004D658`) - so the finisher's halve
    /// lifts and the `0xB4` pick's Evil Seru Magic arm, gated on the word
    /// being null, opens. Last, it sounds the break: `FUN_8004FE5C(0x10D, 3)`
    /// (`0x8004D648..0x8004D660`), routed through the battle cue funnel
    /// ([`World::route_battle_cue`]).
    ///
    /// PORT: FUN_8004CE2C (the Mystic Shield arm, `0x8004D534..0x8004D674`)
    pub(in crate::world) fn tick_mystic_shield(&mut self) {
        const CORT_FIRST_FORM: u16 = 0xB4;
        if !self.battle.mystic_shield_up() {
            return;
        }
        let seat = self.party.party_count as usize;
        let Some(a) = self.actors.get(seat) else {
            return;
        };
        if a.battle_monster_id != Some(CORT_FIRST_FORM) {
            return;
        }
        let visible = a.battle.render_color != 0;
        // `lw v0,0x22C(seat)` / `lhu v0,0x72(v0)` / `sh v0,0x72(sphere)`
        // (`0x8004D578..0x8004D590`): the seat's render node scale, which
        // Evil Seru Magic halves on the caster from arm 21 to arm 27.
        let seat_scale = a.battle.render_scale.unwrap_or(SHIELD_SCALE);
        let anchor = self.shield_anchor(seat);
        if let Some(sphere) = self
            .casting
            .mystic_shield_fx
            .as_mut()
            .and_then(|s| s.parts.first_mut())
        {
            if visible {
                sphere.state.move_substate =
                    legaia_engine_effects::effect_sprite_arm::DRAW_KIND_MULTI as i16;
                sphere.state.field_72 = seat_scale;
                if let Some((pos, _)) = anchor {
                    sphere.state.world_x = pos[0];
                    sphere.state.world_y = pos[1];
                    sphere.state.world_z = pos[2];
                    sphere.origin = Some(pos);
                }
            } else {
                sphere.state.move_substate = 0;
            }
        }
        if !visible {
            return;
        }
        let a = &mut self.actors[seat];
        if a.battle.hp > a.battle.max_hp >> 1 {
            return;
        }
        for (off, clip) in [(0x1EF, 3u8), (0x1F0, 2), (0x1F1, 4), (0x1F2, 5)] {
            if let Some(p) = a.battle.params.get_mut(off - 0x1DF) {
                *p = clip;
            }
        }
        // The burst on the sphere, then the sphere retired.
        let sphere_pose = self
            .casting
            .mystic_shield_fx
            .as_mut()
            .and_then(|s| s.parts.first_mut())
            .map(|p| {
                p.finished = true;
                (
                    [p.state.world_x, p.state.world_y, p.state.world_z],
                    [p.state.render_24, p.state.render_26, p.state.render_28],
                )
            });
        if let Some((pos, rot)) = sphere_pose
            && let Some((bytes, parts)) = self.scus_record_parts(MYSTIC_SHIELD_BURST_RECORD)
        {
            let mut s = legaia_engine_effects::summon::SummonScene::spawn_parts(
                &parts,
                &bytes,
                legaia_engine_effects::summon::EFFECT_MODEL_LIBRARY_BASE,
                pos,
            );
            s.pose_parts(rot, SHIELD_SCALE);
            s.retail_wait_drain = true;
            self.casting.active_action_fx.push(s);
        }
        self.battle.monster_ai_state.flag_bd84 = 0;
        self.route_battle_cue(MYSTIC_SHIELD_BREAK_CUE, MYSTIC_SHIELD_BREAK_CUE_CATEGORY);
    }

    /// Advance the Mystic Shield's parts one battle pass through the move VM -
    /// the part tick `FUN_80021DF4` both parts get from the actor lists like
    /// every other effect actor, `pass` vsyncs of it (the frame step). Drops
    /// the scene once every part is done.
    pub(in crate::world) fn tick_mystic_shield_fx(&mut self, channel_delta: u16, pass: u8) {
        let Some(mut scene) = self.casting.mystic_shield_fx.take() else {
            return;
        };
        self.integrate_battle_part_cyclers(&mut scene.parts, pass);
        {
            let mut host = MoveVmHostImpl {
                world: self,
                current_slot: None,
                deferred_writes: std::collections::BTreeMap::new(),
                field_record_words: None,
                child_spawns: Vec::new(),
            };
            scene.channel_delta = channel_delta;
            scene.tick(&mut host, channel_delta);
        }
        self.queue_battle_part_scrolls_over(&mut scene.parts, pass);
        if !scene.finished() {
            self.casting.mystic_shield_fx = Some(scene);
        }
    }

    /// Seat one SCUS move-VM effect tree on battle seat `slot` the way the
    /// boss-stage arrival's hand-back does:
    /// `FUN_80021B04(seat + 0x34, seat + 0x44, record, 0x1000)`
    /// (`0x801F7170..0x801F7198` in PROT 0968). The trees land in
    /// [`legaia_engine_battle_loop::cast_fx_state::CastFxState::stage_fx`]; a disc-free battle (no
    /// executable to read the records from) seats nothing.
    ///
    /// REF: FUN_80021B04 (the part spawner, ported by `SummonScene::spawn_parts`)
    pub(in crate::world) fn seat_stage_effect_tree(&mut self, record: u32, slot: usize) {
        let Some((pos, rot)) = self.shield_anchor(slot) else {
            return;
        };
        let Some((bytes, parts)) = self.scus_record_parts(record) else {
            return;
        };
        match self.casting.stage_fx.as_mut() {
            Some(s) => s.push_parts_scaled(&parts, &bytes, pos, rot, SHIELD_SCALE),
            None => {
                let mut s = legaia_engine_effects::summon::SummonScene::spawn_parts(
                    &parts,
                    &bytes,
                    legaia_engine_effects::summon::EFFECT_MODEL_LIBRARY_BASE,
                    pos,
                );
                s.pose_parts(rot, SHIELD_SCALE);
                s.retail_wait_drain = true;
                self.casting.stage_fx = Some(s);
            }
        }
    }

    /// Advance the boss-stage effect trees one frame through the part tick
    /// `FUN_80021DF4`, queueing their mode-3 recolours and mode-4 scrolls
    /// onto the battle VRAM like every other battle part.
    pub(in crate::world) fn tick_stage_fx(&mut self, channel_delta: u16, pass: u8) {
        let Some(mut scene) = self.casting.stage_fx.take() else {
            return;
        };
        self.integrate_battle_part_cyclers(&mut scene.parts, pass);
        self.run_stage_cycler_leads(&scene, channel_delta / u16::from(pass.max(1)));
        self.tick_stage_scene(&mut scene, channel_delta);
        self.restore_stage_cyclers(&mut scene.parts);
        self.queue_battle_part_scrolls_over(&mut scene.parts, pass);
        if !scene.finished() {
            self.casting.stage_fx = Some(scene);
        }
    }

    /// The stage scene's part tick for one pass of `channel_delta`.
    fn tick_stage_scene(
        &mut self,
        scene: &mut legaia_engine_effects::summon::SummonScene,
        channel_delta: u16,
    ) {
        let mut host = MoveVmHostImpl {
            world: self,
            current_slot: None,
            deferred_writes: std::collections::BTreeMap::new(),
            field_record_words: None,
            child_spawns: Vec::new(),
        };
        scene.channel_delta = channel_delta;
        scene.tick(&mut host, channel_delta);
    }

    /// Run a cycler seated this pass from its capture's instant to the cast
    /// begin on retail's own pass step (`BattleState::stage_cycler_lead_step`)
    /// and keep what it stands on there, as a seed read at the cast begin
    /// itself would (`StageCyclerTrack`, no lead). The part runs alone on a
    /// copy of the scene: adds, then program, as the pass does. A harness
    /// seat; without the step the replay's own passes run the lead.
    fn run_stage_cycler_leads(
        &mut self,
        scene: &legaia_engine_effects::summon::SummonScene,
        vsync_delta: u16,
    ) {
        let Some(step) = self.battle.stage_cycler_lead_step else {
            return;
        };
        let mut tracks = std::mem::take(&mut self.battle.stage_cycler_tracks);
        for t in tracks
            .iter_mut()
            .filter(|t| t.kept.is_none() && t.lead > 0 && t.elapsed == 0)
        {
            let mut alone = scene.clone();
            alone
                .parts
                .retain(|p| !p.finished && p.state.keyframe_desc == t.rect);
            let delta = self.move_vm.ramp_ratio.max(1) * step;
            for _ in 0..t.lead / u32::from(step) {
                for p in &mut alone.parts {
                    let _ = legaia_engine_field::clut_cell_fx::mode3_integrate(&mut p.state, delta);
                }
                self.tick_stage_scene(&mut alone, vsync_delta * u16::from(step));
            }
            if let Some(p) = alone.parts.first() {
                t.kept = Some(Box::new(p.state.clone()));
                t.lead = 0;
            }
        }
        self.battle.stage_cycler_tracks = tracks;
    }
}

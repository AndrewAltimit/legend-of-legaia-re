//! Scripted VRAM MoveImage stamps: the field-VM queue, the battle-side stamps
//! and part scrolls, and the VRAM appliers.

use super::*;
use legaia_engine_mode::mode::SceneMode;

// --- scripted VRAM MoveImage stamps (field-VM 0x4C n6 sub-0x60) ------------

impl World {
    /// Queue a field-VM `4C 60` VRAM `MoveImage` (the `vram_move_image`
    /// host hook). Applied against the host's software VRAM by
    /// [`Self::apply_script_vram_moves`] - the queue keeps `World`
    /// renderer-free, mirroring the [`Self::spawn_clut_cell_fx`] /
    /// [`Self::step_clut_fx`] split of the sibling sub-`0x61` family.
    pub fn queue_script_vram_move(&mut self, words: [i16; 6]) {
        self.ambient
            .script_vram_moves
            .push(ScriptVramMove::from_words(words));
    }

    /// Drain the queued `4C 60` stamps into `vram` (the host's software
    /// VRAM: play-window's `cpu_vram_base`, a test's scratch
    /// [`psx_tim::Vram`]). Returns `true` when anything was copied (the
    /// host re-uploads its GPU copy).
    ///
    /// Retail hands the literal operands to libgpu unchecked, but no retail
    /// script emits a negative or empty rect - one here is a decode fault,
    /// dropped rather than alias-wrapped.
    ///
    /// REF: FUN_80058490 (the sub-0x60 consumer: `jal` at 0x801E1B84 in the
    /// handler arm 0x801E1B28..0x801E1B90 of FUN_801DE840)
    pub fn apply_script_vram_moves(&mut self, vram: &mut psx_tim::Vram) -> bool {
        let moves = std::mem::take(&mut self.ambient.script_vram_moves);
        let mut wrote = apply_vram_moves(moves, vram);
        for (x, y, set) in std::mem::take(&mut self.ambient.script_vram_stp) {
            wrote |= apply_vram_stp(vram, x, y, set);
        }
        wrote
    }

    /// Apply the battle `MoveImage`s a stage module queued
    /// ([`legaia_engine_battle_loop::battle_state::BattleState::vram_moves`]) to the host's battle VRAM,
    /// in order. Both hosts call it once per battle frame; returns `true`
    /// when any texel moved (the host re-uploads).
    pub fn apply_battle_vram_moves(&mut self, vram: &mut psx_tim::Vram) -> bool {
        let loads = std::mem::take(&mut self.battle.vram_loads);
        let loaded = !loads.is_empty();
        loads.replay(vram);
        if (self.battle.command.is_some() || self.battle_ctx.action_state != 0)
            && let Some(x) = self.battle.cue_clut_seed.take()
        {
            self.battle.vram_moves.insert(
                0,
                legaia_engine_field::script_vram_move::ScriptVramMove {
                    src: (i16::from(x), 476),
                    size: (16, 1),
                    dst: (224, 476),
                },
            );
        }
        let moves = std::mem::take(&mut self.battle.vram_moves);
        let moved = apply_vram_moves(moves, vram);
        // Capture alignment, a cast film's form: the snapshot lands once,
        // ahead of the rolls of the first frame in the state it was taken in
        // (`AmbientFxState::vram_rect_seed_until_state`), and rolls on.
        let mut seeded = false;
        if self.ambient.vram_rect_seed_until_state == Some(self.battle_ctx.action_state)
            && !self.ambient.vram_rect_seed_on_opening
        {
            seeded = self.apply_vram_rect_seed(vram);
            seeded |= self.roll_seeded_rects_on(vram);
            self.ambient.vram_rect_seed.clear();
            self.ambient.vram_rect_seed_until_state = None;
            self.ambient.vram_rect_seed_until_action = false;
        }
        let mut scrolled = false;
        for fx in std::mem::take(&mut self.battle.vram_scrolls) {
            scrolled |= super::super::ambient::apply_scroll_fx(vram, &fx);
        }
        let recoloured = self.apply_battle_cell_fx(vram);
        // Capture alignment (empty outside a retail-compare child): a
        // retail state's live scroller rects, written after the engine's own
        // rotations as the field VRAM pass writes them.
        seeded |= self.apply_vram_rect_seed(vram);
        // The fresh fight's intro timer (`0x0A` / `0x0B`, the plates and the
        // banner) runs ahead of the seeded cast, where the state stood past it:
        // a release on `0x0B` let the rects roll through the whole intro
        // (Cort's shield page stood `72` rows on at the cast's `0x28`).
        if self.ambient.vram_rect_seed_until_action
            && self.ambient.vram_rect_seed_until_state.is_none()
            && !matches!(self.battle_ctx.action_state, 0x00 | 0x0A | 0x0B)
        {
            self.ambient.vram_rect_seed.clear();
            self.ambient.vram_rect_seed_until_action = false;
        }
        moved || loaded || scrolled || recoloured || seeded
    }

    /// Land a seed that waits for its opening
    /// ([`crate::world::AmbientFxState::vram_rect_seed_on_opening`]) on the
    /// frame the host names the recording's opening, as the state's own
    /// instant: a gate film's frame stands on the capture's gate, so the
    /// driver takes its rects back by nothing (`LEGAIA_RC_SCROLL_LAG=0`) and
    /// the opening pass's own rolls, which the hold wrote over, stay
    /// overwritten. Returns whether any texel moved; a no-op once landed.
    ///
    /// A cast film's state can stand far into its action state: Genocidal
    /// Cannon's is saved `40` vsyncs into `0x70`, and landed on the engine's
    /// first pass in `0x70` the sphere's star page rolled `23` rows before
    /// the frame paired with the saved instant, then stood `20` rows on from
    /// retail's through arm 3.
    pub fn land_vram_rect_seed_at_opening(&mut self, vram: &mut psx_tim::Vram) -> bool {
        if !self.ambient.vram_rect_seed_on_opening || self.ambient.vram_rect_seed.is_empty() {
            return false;
        }
        let wrote = self.apply_vram_rect_seed(vram);
        self.ambient.vram_rect_seed.clear();
        self.ambient.vram_rect_seed_until_state = None;
        self.ambient.vram_rect_seed_until_action = false;
        self.ambient.vram_rect_seed_on_opening = false;
        self.ambient.vram_rect_seed_lead = 0;
        wrote
    }

    /// Roll each seeded rect a live scroller of the stage or of the Mystic
    /// Shield fires on in every pass by the vsyncs between the state's instant and the landing
    /// ([`crate::world::AmbientFxState::vram_rect_seed_lead`]). A harness
    /// seat: `cort_evolved_card_pre_doomsday`'s probe injects at vsync `87`,
    /// and the arena's flame-streak rect `(832, 0, 63, 191)` rolls a row a
    /// vsync.
    fn roll_seeded_rects_on(&mut self, vram: &mut psx_tim::Vram) -> bool {
        let lead = std::mem::take(&mut self.ambient.vram_rect_seed_lead);
        if lead == 0 {
            return false;
        }
        let seeded: Vec<(u16, u16, u16, u16)> = self
            .ambient
            .vram_rect_seed
            .iter()
            .map(|(r, _)| *r)
            .collect();
        let step = self.ambient.vram_rect_seed_lead_step.max(2);
        let c = &self.casting;
        let rolls: Vec<_> = c
            .stage_fx
            .iter()
            .chain(c.mystic_shield_fx.iter())
            .flat_map(|scene| scene.parts.iter())
            .filter(|p| {
                !p.finished
                    && p.state.move_submode == legaia_engine_field::vram_scroll::RENDER_MODE_SCROLL
            })
            .filter_map(|p| legaia_engine_field::vram_scroll::rolled_over(&p.state, lead, step))
            .filter(|fx| seeded.contains(&fx.rect))
            .collect();
        let mut wrote = false;
        for fx in rolls {
            wrote |= super::super::ambient::apply_scroll_fx(vram, &fx);
        }
        wrote
    }

    /// The mode-3 recolours the battle parts queued this frame
    /// ([`legaia_engine_battle_loop::battle_state::BattleState::cell_fx`]), in order: each rewrites its
    /// rect from the texels captured when the part first surfaced, through
    /// the `FUN_80019D50` HSV kernel, and lands the result where the retail
    /// `LoadImage` does. A part's first armed tick drops its rect's capture
    /// ([`Self::queue_battle_part_scrolls`]), so each op `0x2C` captures
    /// the rect afresh, as retail's `StoreImage` does.
    ///
    /// PORT: FUN_80019D50 (on the battle effect lists; the texel kernel is
    /// `legaia_engine_field::clut_cell_fx::apply_hsv_cell`)
    fn apply_battle_cell_fx(&mut self, vram: &mut psx_tim::Vram) -> bool {
        use super::super::ambient::{read_rect, write_rect};
        let mut wrote = false;
        for mut f in std::mem::take(&mut self.battle.cell_fx) {
            // Capture alignment (empty outside a retail-compare child): a
            // retail state's live cycler on the same rect writes its own
            // phase, as the field's seeds do (`AmbientFxState::cell_fx_seed`).
            // Only over a part the engine runs: written ahead of it, the
            // seed would be re-captured as the part's source on its first
            // armed tick.
            if let Some(seed) = self
                .ambient
                .cell_fx_seed
                .iter()
                .rev()
                .find(|s| s.rect == f.rect)
            {
                f = *seed;
            }
            let (x, y, w, h) = f.rect;
            if w == 0 || h == 0 || w > 256 || h > 64 {
                continue;
            }
            let src = self
                .battle
                .cell_captures
                .entry(f.rect)
                .or_insert_with(|| read_rect(vram, x, y, w, h));
            let out = legaia_engine_field::clut_cell_fx::apply_hsv_cell(src, &f);
            if read_rect(vram, x, y, w, h) != out {
                write_rect(vram, x, y, w, &out);
                wrote = true;
            }
        }
        // Op `0x30`'s `LoadImage` of the capture, queued behind the mode-3
        // arm's upload in the same frame (the arm runs ahead of the part's
        // VM call), so the capture is what the frame ends on.
        for (rect, src) in std::mem::take(&mut self.battle.cell_restores) {
            let cached = self.battle.cell_captures.remove(&rect);
            if let Some(src) = src.or(cached) {
                wrote |= super::super::ambient::restore_rect(vram, rect, &src);
            }
        }
        wrote
    }

    /// The mode-4 render tail of the part tick for every live part of an
    /// effect scene ticked in battle: `FUN_80021DF4` runs the cyclic VRAM
    /// scroller after the VM call on any part whose `+0x5A` is `4`
    /// (`0x80022CB8`), whatever list the part sits on, so a battle effect's
    /// scroller animates its rect exactly as a field ambient one does
    /// ([`legaia_engine_field::vram_scroll`]). The fired rotations queue on
    /// [`legaia_engine_battle_loop::battle_state::BattleState::vram_scrolls`] for the hosts' battle VRAM.
    ///
    /// PORT: FUN_80021DF4 (the mode-4 arm, `0x80022CB8..0x80022EE0`, on the
    /// battle effect lists)
    pub(crate) fn queue_battle_part_scrolls(
        &mut self,
        parts: &mut [legaia_engine_effects::summon::SummonPartRuntime],
    ) {
        self.queue_battle_part_scrolls_over(parts, 1);
    }

    /// [`Self::queue_battle_part_scrolls`] for a part tick that spans
    /// `vsyncs` vsyncs (the summon parts on retail's battle cadence,
    /// [`Self::summon_fx_pass_vsyncs`]): the mode-3 HSV adds and the mode-4
    /// countdown take that many vsyncs' delta in the one tick, as the rest of
    /// the part tick does.
    pub(crate) fn queue_battle_part_scrolls_over(
        &mut self,
        parts: &mut [legaia_engine_effects::summon::SummonPartRuntime],
        vsyncs: u8,
    ) {
        if self.mode != SceneMode::Battle {
            return;
        }
        // The arm's step is the battle frame's own (`0x1F800393`), which is
        // the vsyncs this pass spans: the scroller moves `+0xCE` rows a vsync
        // at any step. The display clock's `frame_step` is not it: it reads
        // `3` in a battle and tripled every battle scroller's speed.
        let step = vsyncs.max(1);
        for part in parts.iter_mut().filter(|p| !p.finished) {
            if part.state.move_submode != legaia_engine_field::vram_scroll::RENDER_MODE_SCROLL {
                continue;
            }
            if let Some(fx) =
                legaia_engine_field::vram_scroll::mode4_integrate(&mut part.state, step)
            {
                let (axes, irqs) = fx.cost_units();
                self.battle.uncounted_cycles +=
                    u64::from(axes) * legaia_engine_field::vram_scroll::STRIP_ROTATE_CYCLES;
                self.battle.uncounted_console_cycles +=
                    u64::from(axes) * legaia_engine_field::vram_scroll::STRIP_ROTATE_CONSOLE_CYCLES;
                self.battle.uncounted_transfers += irqs;
                self.battle.vram_scrolls.push(fx);
            }
        }
    }

    /// The mode-3 arm of the part tick for every live part of a battle
    /// effect scene: a `0x4000` part's HSV adds integrate each pass, and from
    /// its second armed frame on it recolours the rect its op `0x2C` captured
    /// (PROT 0929's arm-14 part `0x801F95A8` hue-cycles the scanline
    /// backdrop's CLUT row 488). Retail's arm (`0x800226D8..0x80022868`) sits
    /// in `FUN_80021DF4` ahead of the part's `FUN_80023070` call
    /// (`0x80022BA4`), so a host calls this before the scene's VM pass: a rate
    /// an op stores takes effect on the next pass, and the triangle a loop of
    /// `+32` / `-32` rate stores walks keeps its top and bottom.
    ///
    /// PORT: FUN_80021DF4 (the mode-3 arm, `0x800226D8..0x80022868`, on the
    /// battle effect lists)
    pub(crate) fn integrate_battle_part_cyclers(
        &mut self,
        parts: &mut [legaia_engine_effects::summon::SummonPartRuntime],
        vsyncs: u8,
    ) {
        if self.mode != SceneMode::Battle {
            return;
        }
        let delta = self.move_vm.ramp_ratio.max(1) * vsyncs.max(1);
        for part in parts.iter_mut().filter(|p| !p.finished) {
            self.integrate_battle_part_cycler(part, delta);
        }
    }

    /// [`Self::integrate_battle_part_cyclers`] for one part, by `delta` (the
    /// ramp ratio times the pass's vsyncs). The seat frame's part tick runs
    /// the arm too: the seater's own VM run has stored the rates and armed
    /// the gate by then (`FUN_80021B04`, `jal 0x80023070` at `0x80021DC0`),
    /// so a cycler leaves its seat frame one step of its rates on and with
    /// its gate at `2`. PROT 0921's two backdrop cyclers read `+0x90 = 4`,
    /// `+0x9C = 2` on the frame arm 3 seats them, a step-`1` frame.
    ///
    /// REF: FUN_80021B04 (the seater, whose VM run precedes the seat frame's tick)
    pub(crate) fn integrate_battle_part_cycler(
        &mut self,
        part: &mut legaia_engine_effects::summon::SummonPartRuntime,
        delta: u8,
    ) {
        if self.mode != SceneMode::Battle
            || part.finished
            || part.state.move_submode != legaia_engine_effects::summon::RenderMode::Particle.raw()
        {
            return;
        }
        // A capture's seat (`BattleState::stage_cycler_seeds`): the state's
        // cycler phase, on the part's first armed pass.
        if part.state.field_9c != 0
            && let Some(i) = self
                .battle
                .stage_cycler_seeds
                .iter()
                .position(|s| s.rect == part.state.keyframe_desc)
        {
            let seed = self.battle.stage_cycler_seeds.remove(i);
            let st = &mut part.state;
            [st.tween_src_x, st.tween_src_y, st.tween_src_z] = seed.hsv;
            [st.tween_scale_x, st.tween_scale_y, st.tween_scale_z] = seed.rates;
            st.field_9c = seed.gate;
            if let Some(vm) = seed.vm {
                st.pc = vm.pc;
                st.wait_timer = vm.wait;
                [st.field_88, st.field_8a] = vm.loop_pcs;
                [st.field_8c, st.field_8e] = vm.loop_counts;
            }
            let d = st.keyframe_desc;
            if !seed.capture.is_empty()
                && usize::from(d[2]) * usize::from(d[3]) == seed.capture.len()
            {
                self.battle
                    .cell_captures
                    .insert((d[0], d[1], d[2], d[3]), seed.capture);
            }
            if let Some(lead) = seed.lead_vsyncs {
                // A seed read at the cast begin itself is kept as seated: the
                // seat pass's own part tick runs the program on (its wait
                // drained `56` on Doomsday's), and the state it leaves is not
                // retail's at the cast begin. Kept from the next pass, the
                // row's flips fell two passes early from the first one on.
                let kept = (lead == 0).then(|| Box::new(part.state.clone()));
                self.battle.stage_cycler_tracks.push(
                    legaia_engine_battle_loop::battle_state::StageCyclerTrack {
                        rect: d,
                        elapsed: 0,
                        lead,
                        kept,
                    },
                );
            }
            // The state's adds are the ones its last pass left: the seat
            // pass does not integrate them again.
            return;
        }
        // A seed read at the cast begin itself (a recording's RAM there, no
        // lead) is what the cast begin's pass stands on: retail's row 479
        // reads `176` at vsyncs `93` and `95` and `164` from the next state's
        // first pass, so the restoring pass leaves it alone and it goes back
        // after the pass's part tick ([`Self::restore_stage_cyclers`]). A
        // lead run keeps the state a pass short of the cast begin, which
        // that pass integrates.
        if self.track_stage_cycler(part, delta) {
            return;
        }
        if part.state.field_9c == 1 {
            let d = &part.state.keyframe_desc;
            self.battle.cell_captures.remove(&(d[0], d[1], d[2], d[3]));
        }
        if let Some(fx) = legaia_engine_field::clut_cell_fx::mode3_integrate(&mut part.state, delta)
        {
            self.queue_battle_cell_fx(fx);
        }
    }

    /// Queue one recolour and note what its call costs the frame. The texels
    /// are the rect's capture; before the host's VRAM has given one, each is
    /// taken as lit.
    fn queue_battle_cell_fx(&mut self, fx: legaia_engine_field::clut_cell_fx::ClutCellFx) {
        use legaia_engine_field::clut_cell_fx::{HSV_UPLOAD_CYCLES, hsv_cell_cycles};
        let lit;
        let src = match self.battle.cell_captures.get(&fx.rect) {
            Some(src) => src,
            None => {
                lit = vec![0x7FFF; usize::from(fx.rect.2) * usize::from(fx.rect.3)];
                &lit
            }
        };
        let cycles = hsv_cell_cycles(src, &fx) + HSV_UPLOAD_CYCLES;
        self.battle.uncounted_cycles += cycles;
        self.battle.uncounted_console_cycles +=
            cycles * legaia_engine_battle_loop::console_cost::CLUT_CELL_MILLI / 1000;
        self.battle.uncounted_transfers += legaia_engine_field::vram_scroll::image_transfers(
            u32::from(fx.rect.2) * u32::from(fx.rect.3),
        );
        self.battle.cell_fx.push(fx);
    }

    /// A seated cycler's run to the cast begin
    /// ([`legaia_engine_battle_loop::battle_state::StageCyclerTrack`]): the
    /// part's state is kept once it has run the retail vsyncs from the state
    /// to the cast begin, and put back on the cast begin's first pass, so the
    /// replay's longer opening leaves the cycler where retail's stands. A
    /// harness seat; the part's own program runs it there from the state's
    /// adds, rates and VM position. `true` when this pass put back a seed
    /// read at the cast begin itself (no lead), which it does not integrate.
    fn track_stage_cycler(
        &mut self,
        part: &mut legaia_engine_effects::summon::SummonPartRuntime,
        delta: u8,
    ) -> bool {
        if self.battle.stage_cycler_tracks.is_empty() {
            return false;
        }
        let rect = part.state.keyframe_desc;
        let Some(i) = self
            .battle
            .stage_cycler_tracks
            .iter()
            .position(|t| t.rect == rect)
        else {
            return false;
        };
        // Cast begin (`0x28`) or a heal's (`0x3C`), as the film's recorder
        // keys it.
        let begun = matches!(self.battle_ctx.action_state, 0x28 | 0x3C);
        let t = &mut self.battle.stage_cycler_tracks[i];
        if begun {
            let kept = t.kept.take();
            let at_cast = t.lead == 0;
            self.battle.stage_cycler_tracks.remove(i);
            return match kept {
                // A seed read at the cast begin stands for the cast begin's
                // pass as retail's rows show it (`176`, wait `336` at
                // vsyncs `93` and `95`): it goes back after this pass's part
                // tick, which neither integrates it nor drains its wait.
                // The pass still draws on the seed's row: the adds are the
                // ones retail's cast-begin pass uploaded.
                Some(kept) if at_cast => {
                    let mut shown = kept.clone();
                    if let Some(fx) =
                        legaia_engine_field::clut_cell_fx::mode3_integrate(&mut shown, 0)
                    {
                        self.queue_battle_cell_fx(fx);
                    }
                    self.battle.stage_cycler_restores.push((rect, kept));
                    true
                }
                Some(kept) => {
                    part.state = *kept;
                    false
                }
                None => false,
            };
        }
        // The pass spans `[elapsed, elapsed + vsyncs)`: keep the state at
        // whichever of its ends lies nearer the retail lead.
        let vsyncs = (u32::from(delta) / u32::from(self.move_vm.ramp_ratio.max(1))).max(1);
        if t.kept.is_none() && (t.elapsed >= t.lead || 2 * (t.lead - t.elapsed) <= vsyncs) {
            t.kept = Some(Box::new(part.state.clone()));
        }
        t.elapsed += vsyncs;
        false
    }

    /// A strike film's gate: every tracked cycler goes back to the state its
    /// capture held, drawn on this pass. A cast film's go back at the cast
    /// begin ([`Self::track_stage_cycler`]); a strike film has none. A harness
    /// seat.
    pub fn land_stage_cyclers(&mut self) {
        let tracks = std::mem::take(&mut self.battle.stage_cycler_tracks);
        let mut scene = self.casting.stage_fx.take();
        for t in tracks {
            let part = scene
                .iter_mut()
                .flat_map(|s| s.parts.iter_mut())
                .find(|p| !p.finished && p.state.keyframe_desc == t.rect);
            if let (Some(part), Some(kept)) = (part, t.kept) {
                part.state = *kept;
                let mut shown = part.state.clone();
                if let Some(fx) = legaia_engine_field::clut_cell_fx::mode3_integrate(&mut shown, 0)
                {
                    self.queue_battle_cell_fx(fx);
                }
            }
        }
        self.casting.stage_fx = scene;
    }

    /// Put back the cast-begin seeds [`Self::track_stage_cycler`] held over
    /// this pass's part tick, onto `parts` by rect.
    pub(crate) fn restore_stage_cyclers(
        &mut self,
        parts: &mut [legaia_engine_effects::summon::SummonPartRuntime],
    ) {
        for (rect, kept) in std::mem::take(&mut self.battle.stage_cycler_restores) {
            if let Some(p) = parts
                .iter_mut()
                .find(|p| !p.finished && p.state.keyframe_desc == rect)
            {
                p.state = *kept;
            }
        }
    }

    /// Drop this frame's queued battle VRAM edits unapplied - the hosts'
    /// path when no battle VRAM is resident to apply them to.
    pub fn discard_battle_vram_edits(&mut self) {
        self.battle.vram_moves.clear();
        self.battle.vram_scrolls.clear();
        self.battle.cell_fx.clear();
        self.battle.cell_restores.clear();
        self.battle.vram_loads = Default::default();
    }
}

/// One `4C D4` / `4C D5` run: `StoreImage` the 16x1 rect at `(x, y)`, set the
/// mask bit on every non-zero word (`set`) or clear it on every word but the
/// mask-only `0x8000`, and `LoadImage` it back. The bit is what keeps a CLUT
/// entry an HSV cycler later darkens to black opaque: a `0x0000` entry is
/// transparent, `0x8000` is black.
///
/// PORT: FUN_801DE840 (`4C D4` / `4C D5` arm; `StoreImage` / `LoadImage`)
/// REF: FUN_8005842C (`StoreImage`), FUN_800583C8 (`LoadImage`) - libgpu
/// wrappers this replays against the port's VRAM model
fn apply_vram_stp(vram: &mut psx_tim::Vram, x: u16, y: u16, set: bool) -> bool {
    if usize::from(x) + 16 > 1024 || usize::from(y) >= 512 {
        return false;
    }
    let mut changed = false;
    let mut bytes = Vec::with_capacity(32);
    for i in 0..16usize {
        let w = vram.pixel(usize::from(x) + i, usize::from(y));
        let n = if set {
            if w != 0 { w | 0x8000 } else { w }
        } else if w != 0x8000 {
            w & 0x7FFF
        } else {
            w
        };
        changed |= n != w;
        bytes.extend_from_slice(&n.to_le_bytes());
    }
    if changed {
        vram.write_block(x, y, 16, 1, &bytes);
    }
    changed
}

/// The shared `MoveImage` kernel behind the field and battle queues.
fn apply_vram_moves(moves: Vec<ScriptVramMove>, vram: &mut psx_tim::Vram) -> bool {
    let mut wrote = false;
    for mv in moves {
        let (sx, sy) = mv.src;
        let (w, h) = mv.size;
        let (dx, dy) = mv.dst;
        if w <= 0 || h <= 0 || sx < 0 || sy < 0 || dx < 0 || dy < 0 {
            continue;
        }
        vram.move_image(
            sx as u16, sy as u16, w as u16, h as u16, dx as u16, dy as u16,
        );
        wrote = true;
    }
    wrote
}

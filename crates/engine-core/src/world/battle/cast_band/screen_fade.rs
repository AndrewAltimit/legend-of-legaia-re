//! Cast-band screen draws: the cross beam and the screen-fade quads.

use super::*;
use legaia_engine_mode::mode::SceneMode;

impl World {
    /// PROT 0948's beam counter while its builder ran on this module tick -
    /// the one input `legaia_render_kernels::cast_beam::cross_beam_prims` builds
    /// the frame's beam packets from, on both hosts. `None` outside arm 3.
    pub fn cross_beam_draw(&self) -> Option<i32> {
        (self.mode == SceneMode::Battle && self.casting.module_beam_live)
            .then_some(self.casting.module_beam_counter)
    }

    /// PROT 0910's (Swordie) packet builders on the module's last pass -
    /// the split panels and the slash streak
    /// ([`legaia_engine_cast::seru_magic_ticks::SwordieDraw`]), which
    /// `legaia_render_kernels::cast_swordie` builds for both hosts. `None`
    /// outside a live Swordie cast.
    pub fn swordie_draw(&self) -> Option<legaia_engine_cast::seru_magic_ticks::SwordieDraw> {
        let st = self.casting.summon_stager.as_ref()?;
        (self.mode == SceneMode::Battle
            && self.cast_module_for(st.spell_id)
                == Some(legaia_engine_cast::seru_magic_ticks::SWORDIE_ENTRY))
        .then_some(self.casting.module_swordie.draw)
    }

    /// The full-screen fade quad to composite this frame, as
    /// `(rgb 0xRRGGBB, abr_mode, ot_index)` for
    /// `legaia_render_kernels::screen_prim::fade_prim` - `None` while no fade is
    /// live or its start delay is still running (retail's tick returns `-1`
    /// and draws nothing). The ABR mode is the template's kind word and the
    /// OT index the id `FUN_80024E80` stamped (`AddPrim(ot + id*4, ..)` in
    /// `FUN_80024EE4`).
    pub fn screen_fade_draw(&self) -> Option<(u32, u8, u32)> {
        fade_draw(self.presentation.fade.as_ref()?)
    }

    /// Step every live screen fade `vsyncs` on, as the world tick steps them
    /// (`frame_tick::mode_tick`), outside a tick. A capture harness seat: a
    /// retail state saved past the flip shows its fades one pass nearer the
    /// RAM than the rest of its frame, since the fade actor links its quad
    /// into the table of the pass it steps for.
    pub fn lead_screen_fades(&mut self, vsyncs: u16) {
        self.step_screen_fades(u8::try_from(vsyncs).unwrap_or(u8::MAX));
    }

    /// Step every live screen fade `n` vsyncs on; `0` holds them.
    pub(crate) fn step_screen_fades(&mut self, n: u8) {
        if n == 0 {
            return;
        }
        if let Some(fade) = &mut self.presentation.fade
            && !fade.step_vsyncs(n)
            && !fade.holds_at_end()
        {
            self.presentation.fade = None;
        }
        self.presentation.join_next_pass_fades();
        self.presentation
            .module_fades
            .retain_mut(|f| f.step_vsyncs(n) || f.holds_at_end());
        self.step_battle_entry_fade(n);
        self.casting.step_cast_hook_fades(n);
    }

    /// How far this tick steps the field's fades. The fade actor
    /// (`FUN_80025000`) is a node of the actor lists: it takes the frame's
    /// whole `DAT_1F800393` on the game frame and holds between two. Under
    /// the smooth field actors ([`crate::world::WorldToggles::smooth_actors`])
    /// it takes one a vsync, as the bodies it covers are drawn.
    pub(crate) fn field_fade_vsyncs(&self) -> u8 {
        if self.toggles.smooth_actors || !self.clock.game_tick_live {
            1
        } else if self.clock.game_tick_fired {
            self.clock.frame_step.max(1)
        } else {
            0
        }
    }

    /// Seat a fade a battle-pass caller spawned into [`ScreenFxState::fade`]
    /// and step it on its spawn pass. The battle frame driver `FUN_80046A20`
    /// heads actor list `0x8007C34C`, the spawner `FUN_80024E80` links its
    /// actor at that list's tail, and the walk `FUN_8002519C` reaches it later
    /// in the same pass, so a fade spawned from the battle SM or a cast
    /// module's tick has run its first `DAT_1F800393` of ramp by the pass's
    /// draw. The world tick steps its fades ahead of the battle tick, so the
    /// step is taken here.
    ///
    /// [`ScreenFxState::fade`]: crate::world::ScreenFxState::fade
    pub(crate) fn spawn_battle_pass_fade(
        &mut self,
        template: &legaia_engine_system::fade::FadeTemplate,
        id: i16,
    ) {
        legaia_engine_system::fade::spawn_fade(&mut self.presentation.fade, template, id);
        let pass = self.battle.anim_pass_vsyncs;
        self.presentation.fade_spawn_step = pass;
        if pass > 0
            && let Some(fade) = &mut self.presentation.fade
            && !fade.step_vsyncs(pass)
            && !fade.holds_at_end()
        {
            self.presentation.fade = None;
        }
    }

    /// Step the stage loader's entry fade-in `vsyncs` on, dropping it when
    /// its ramp and one-frame hold have run (hold `1`).
    pub(crate) fn step_battle_entry_fade(&mut self, vsyncs: u8) {
        if let Some(f) = &mut self.battle.entry_fade
            && !f.step_vsyncs(vsyncs)
        {
            self.battle.entry_fade = None;
        }
    }

    /// Every live full-screen fade quad this frame, the world's fade first
    /// and then the module fades running beside it
    /// ([`crate::world::ScreenFxState::module_fades`], and the fades the
    /// presentation hook spawned), each as
    /// [`Self::screen_fade_draw`] gives it. Both hosts composite the list.
    ///
    /// The battle's entry fade ([`Self::battle_entry_fade_draw`]) leads it:
    /// battle init spawns it before any other fade actor of the fight.
    pub fn screen_fade_draws(&self) -> Vec<(u32, u8, u32)> {
        self.battle_entry_fade_draw()
            .into_iter()
            .chain(
                self.presentation
                    .fade
                    .iter()
                    .chain(self.presentation.module_fades.iter())
                    .chain(self.casting.module_pres.fades.iter().map(|f| &f.state))
                    .filter_map(fade_draw),
            )
            .collect()
    }
}

/// One fade's quad, `None` while its start delay runs.
fn fade_draw(f: &legaia_engine_system::fade::FadeState) -> Option<(u32, u8, u32)> {
    if !f.visible() {
        return None;
    }
    let [r, g, b] = f.rgb();
    Some((
        (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b),
        f.kind.clamp(0, 3) as u8,
        f.mode[2].max(0) as u32,
    ))
}

#[cfg(test)]
mod tests {
    use crate::world::World;

    /// A fade the battle pass spawns has run that pass's step by its first
    /// draw: Fatal Decision's landing flash (`0x20` vsyncs, white to black),
    /// spawned on a one-vsync pass, draws `0xFF - 0x3FC0 / 0x20 >> 6` and
    /// then three steps a pass, as retail's table words read (`0x4F` seven
    /// passes on).
    #[test]
    fn a_battle_pass_fade_steps_on_its_spawn_pass() {
        let mut w = World::new();
        let t = legaia_engine_system::fade::FadeTemplate {
            kind: 1,
            duration: 0x20,
            start_rgb: [0xFF; 3],
            end_rgb: [0; 3],
            mode: [0, 0, 1],
        };
        w.battle.anim_pass_vsyncs = 1;
        w.spawn_battle_pass_fade(&t, 1);
        assert_eq!(w.presentation.fade_spawn_step, 1);
        assert_eq!(w.screen_fade_draw().map(|d| d.0), Some(0x00F7_F7F7));
        w.lead_screen_fades(3 * 7);
        assert_eq!(w.screen_fade_draw().map(|d| d.0), Some(0x004F_4F4F));
    }

    /// A fade a part's stager call spawned joins the fades on the next pass
    /// and first draws one step down its ramp (PROT 0963's stager arm 2).
    #[test]
    fn a_stager_fade_first_draws_a_pass_on() {
        let mut w = World::new();
        let t = legaia_engine_battle_vm::battle_action::summon_fade_template(
            &legaia_engine_cast::cast_module_ticks::GENOCIDAL_CANNON_STAGER_FADE,
        );
        let mut seat = None;
        legaia_engine_system::fade::spawn_fade(&mut seat, &t, 1);
        let mut stepped = seat.expect("fade");
        w.presentation.module_fades_next_pass.extend(seat);
        assert!(w.screen_fade_draws().is_empty(), "not drawn on its pass");
        w.lead_screen_fades(4);
        stepped.step_vsyncs(4);
        let draws = w.screen_fade_draws();
        assert_eq!(draws.len(), 1);
        let [r, g, b] = stepped.rgb();
        let rgb = (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b);
        assert_eq!(draws[0].0, rgb);
        assert_ne!(rgb, 0x00FF_F0C0, "one step down the ramp");
    }
}

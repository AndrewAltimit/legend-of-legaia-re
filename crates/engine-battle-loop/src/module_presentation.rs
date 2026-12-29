//! The slot-B presentation hook's per-cast state (`engine-core`'s
//! `World::run_module_presentation` steps it).

use crate::cast_fx_state::CastFxState;
use legaia_overlay_images::cast_presentation::HandleSlot;

/// One fade a module arm spawned through the hook: the fade actor, the call
/// site that spawned it, and the slot the arm parked its pointer in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HookFade {
    pub site: u32,
    pub slot: Option<HandleSlot>,
    pub state: legaia_engine_system::fade::FadeState,
}

/// The presentation hook's per-cast state.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ModulePresentation {
    /// The `(body, arm)` whose once-per-arm calls have fired.
    pub entered: Option<(u32, u8)>,
    /// The colour-wash block `ctx[+0x27A..]`.
    pub wash: legaia_render_kernels::cast_colour_wash::CastColourWash,
    /// The module's last tick ran the dispatchers' tail with the wash armed.
    pub wash_live: bool,
    /// The armed wash (`FUN_8004695C`) the module's last tick armed.
    pub armed_wash: Option<u32>,
    /// The frame step a way-out alpha add on this tick stood for (`0` when
    /// none ran): the passing tick is retail's whole pass, so a wash it
    /// arms takes the whole step's scroll too ([`Self::finish_cast_wash_tick`]).
    pub wash_pass_vsyncs: u8,
    /// The fades the hook spawned, live until they land or an arm kills them
    /// (`World::screen_fade_draws` composites them beside the band's).
    pub fades: Vec<HookFade>,
    /// Ticks the current arm has held (run without moving the phase).
    pub arm_held: u32,
    /// The band's flash-out no longer sits in `ctx[+0x102C]`: a module arm
    /// killed it there or parked a fade of its own over it.
    pub band_fade_unparked: bool,
    /// Arms passed on their first tick although they can hold, this cast -
    /// calls the hook skipped because the port does not pace them.
    pub unpaced_arms: u32,
    /// The handle slots an arm parked a seated part in, by the spawn record
    /// it was seated off (`PresentationCall::PartStore`): a later kill of
    /// the slot halts the parts of that record.
    pub part_slots: Vec<(HandleSlot, u32)>,
    /// The module word the engine carries, `(VA, value)`, as the tick that
    /// just ran opened on it: what a site's
    /// [`legaia_overlay_images::cast_presentation::WordGuard`] reads.
    pub word_in: Option<(u32, i32)>,
}

impl ModulePresentation {
    /// The hook's state as a cast begins behind this one. The colour-wash
    /// block is battle-context storage that no cast start clears, so the next
    /// module opens on the scroll and rate the last one left: a second Big
    /// Wave (PROT 0946), which stores no scroll, runs its sky bands on from
    /// where the first's stopped. The alpha is `0` between casts, stored by
    /// each module's own way out.
    pub fn for_next_cast(&self) -> Self {
        Self {
            wash: legaia_render_kernels::cast_colour_wash::CastColourWash {
                alpha: 0,
                ..self.wash
            },
            ..Self::default()
        }
    }
}

impl CastFxState {
    /// Park a part a module seated outside its tick body (a stager arm's
    /// seat) in handle slot `slot`, as a tick-body `PartStore` would, so the
    /// module's later kill of the slot halts it.
    /// Halt the part a module parked in handle slot `slot`, as a tick-body
    /// `ActorKill` of the slot does: a stager arm's halt (PROT 0923's arm 1).
    pub fn kill_parked_module_part(
        &mut self,
        slot: legaia_overlay_images::cast_presentation::HandleSlot,
    ) {
        let mut killed = Vec::new();
        self.module_pres.part_slots.retain(|&(s, rec)| {
            if s == slot {
                killed.push(rec);
            }
            s != slot
        });
        if let Some(scene) = self.active_summon.as_mut() {
            for part in &mut scene.parts {
                if part.tag.is_some_and(|t| killed.contains(&t)) {
                    part.finished = true;
                }
            }
        }
    }

    pub fn park_module_part(
        &mut self,
        slot: legaia_overlay_images::cast_presentation::HandleSlot,
        record: u32,
    ) {
        let ps = &mut self.module_pres.part_slots;
        ps.retain(|&(s, _)| s != slot);
        ps.push((slot, record));
    }

    /// Step the hook's fades one vsync. A fade held at its end colour (hold
    /// `-1`) lives until an arm kills it; one the module never killed is
    /// dropped once no cast module is resident, so a band that ends on a
    /// held tint does not leave it over the rest of the battle.
    pub fn step_cast_hook_fades(&mut self, vsyncs: u8) {
        let resident = self.summon_stager.is_some() || self.capture_spell.is_some();
        self.module_pres
            .fades
            .retain_mut(|f| f.state.step_vsyncs(vsyncs) || (resident && f.state.holds_at_end()));
    }

    /// The dispatchers' tail: an armed colour wash steps its scroll and
    /// draws on this tick.
    ///
    /// The emitter steps the scroll by `step * rate` (`0x801F2444..0x801F24DC`)
    /// on every pass it draws, which an engine tick folds at one vsync. A wash
    /// armed by the add on its arm's way out is armed on the one tick that
    /// passes, which stands for retail's whole pass, and the tail runs on that
    /// same pass: it steps the whole frame step. PROT 0946's Big Wave arms its
    /// wash so; folded at one, its bands ran `(step - 1) * rate` lines behind
    /// retail's for the rest of the cast.
    ///
    /// The same holds for a wash that a plain store arms behind the arm's
    /// countdown gate, as PROT 0923's Gilium does (`sb v0,0x27a(v1)` at
    /// `0x801F7CCC`, behind the `bgtz` at `0x801F7C10`): the pass that leaves
    /// the arm steps the scroll by the whole frame step, of which the engine
    /// ticked `ticked` vsyncs before the wash was armed. Without them the
    /// backdrop's wave stood three lines from retail's at step `4`.
    ///
    /// So does any pass that leaves an arm: `rest` is the vsyncs of it the
    /// engine does not tick. Folded at one, Mule's (PROT 0929) scanline wave
    /// fell one or two lines further behind on every arm.
    ///
    /// `ticked` is the vsyncs of the pass the engine ticked before this one.
    /// Retail's pass runs the module ahead of the emitter, so a pass that
    /// clears the alpha scrolls nothing: Doomsday's arm 7 leaves the scroll at
    /// `189`, where arm 10 picks it up again (a RAM image of each).
    pub fn finish_cast_wash_tick(&mut self, rest: u8, ticked: u8) {
        let entered = !self.module_pres.wash_live;
        let pass = std::mem::take(&mut self.module_pres.wash_pass_vsyncs);
        let w = &mut self.module_pres.wash;
        self.module_pres.wash_live = w.armed();
        if w.armed() {
            let owed = if entered {
                pass.max(ticked + 1 + rest)
            } else {
                1 + rest
            };
            w.step_scroll(owed);
        } else if !entered {
            w.unstep_scroll(ticked);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn armed_wash(casting: &mut CastFxState) {
        let w = &mut casting.module_pres.wash;
        w.store(0x27A, 0x80);
        w.store(0x27C, 224);
        w.store(0x32C, 1);
        w.store(0x32A, 10);
    }

    /// The pass that arms the wash behind its arm's countdown scrolls by the
    /// whole frame step: the vsyncs ticked before the store, the tick itself
    /// and the ones the engine does not tick.
    #[test]
    fn arming_pass_scrolls_by_the_whole_frame_step() {
        let mut casting = CastFxState::default();
        armed_wash(&mut casting);
        casting.finish_cast_wash_tick(1, 2);
        assert_eq!(casting.module_pres.wash.scroll, 14);
        // Armed already: the ticks ahead of this one have scrolled their own.
        casting.finish_cast_wash_tick(1, 2);
        assert_eq!(casting.module_pres.wash.scroll, 16);
        casting.finish_cast_wash_tick(0, 0);
        assert_eq!(casting.module_pres.wash.scroll, 17);
    }

    /// A pass armed by the add on the arm's way out carries its own span, and
    /// the two counts of one pass are not added.
    #[test]
    fn an_arming_pass_with_its_own_span_is_counted_once() {
        let mut casting = CastFxState::default();
        armed_wash(&mut casting);
        casting.module_pres.wash_pass_vsyncs = 4;
        casting.finish_cast_wash_tick(0, 3);
        assert_eq!(casting.module_pres.wash.scroll, 14);
    }
}

//! Full-screen presentation state: fades, tints, the screen-effect widget host and the cinematic bars.
//!
//! One subsystem's state, held as a unit on the composite [`World`].
//! Fields keep their retail provenance notes.

/// Full-screen presentation state: fades, tints, the screen-effect widget host and the cinematic bars.
#[derive(Debug)]
pub struct ScreenFxState {
    /// Active full-screen fade, staged by the battle SM's escape teardown
    /// (retail state `0x66` spawns the `DAT_801C9070` black→white ramp via
    /// the fade-primitive spawner `FUN_80024E80`). Stepped once per
    /// [`crate::world::World::tick`]; dropped when the ramp completes. Hosts draw an
    /// overlay from [`legaia_engine_system::fade::FadeState::rgb`] while this is `Some`.
    pub fade: Option<legaia_engine_system::fade::FadeState>,
    /// The vsyncs [`Self::fade`] was stepped on the pass that spawned it:
    /// the summon band's flashes tick on their spawn pass
    /// (`BattleHostImpl::spawn_screen_fade`), by that pass's step. `0` for
    /// a fade that did not. The capture gate reads the flash's age past
    /// its spawn pass off it (`legaia_engine_capture::phase_gate::RetailFade::spawn_step`).
    pub fade_spawn_step: u8,
    /// Further full-screen fades running beside [`Self::fade`]: retail's
    /// fade spawner allocates a pool actor per call, so a module can run its
    /// own ramps while the summon band's flash is still up (PROT 0905's
    /// white rise over the band's flash-out), and every map install spawns
    /// its entry pair here (`FUN_8003ADAC`,
    /// [`crate::world::World::seat_map_install_tail`]). Stepped and drawn like
    /// [`Self::fade`], dropped as each lands; cleared with the battle.
    pub(crate) module_fades: Vec<legaia_engine_system::fade::FadeState>,
    /// The curtain lifting off the field behind a shop or the prize counter
    /// ([`MenuReturnLift`]).
    pub(crate) menu_return_lift: Option<super::field_warp::MenuReturnLift>,
    /// Fades a summon part's stager call spawned inside the part tick
    /// (`FUN_80024E80` under the move VM's op `0x20`), joining
    /// [`Self::module_fades`] on the next pass. Retail's part walker runs
    /// after the pass has ticked its fade actors, so such a fade first steps,
    /// and first draws, one pass on: Genocidal Cannon's white (PROT 0963's
    /// stager arm 2) shows its first frame already one step down the ramp,
    /// a pass after the call.
    pub(crate) module_fades_next_pass: Vec<legaia_engine_system::fade::FadeState>,
    /// The live **screen-effect colour tween** the field VM's op `0x34`
    /// sub-0 arm installs - the pool slot retail keeps in `_DAT_8007B62C`.
    ///
    /// The op is a walk-out/walk-in pair, not a value ramp: it retires
    /// whatever slot this names, spawns a tween from the *previous* target
    /// down to black with a one-frame hold, and then spawns the new one from
    /// black up to its operand RGB with a `-1` hold. Both tweens emit
    /// `FUN_80024EE4` pushes, which is the one representation of this
    /// effect - see [`crate::world::World::screen_tint_pushes`].
    pub effect_tween_slot: Option<usize>,
    /// The target RGB the last op `0x34` sub-0 latched - retail's
    /// `_DAT_8007BCCD/CE/CF`, read by the *next* instruction as the walk-out
    /// tween's start colour.
    pub(crate) effect_target_rgb: [i16; 3],
    /// Template `[0]`, the tween's **blend** - retail `_DAT_8007BCE0`,
    /// written `(op0 & 1) != 0 ? 2 : 1` at `0x801DFD7C..0x801DFD8C`.
    pub effect_blend: i16,
    /// The spawner's `a1`, the push's screen-effect **kind** - retail
    /// `_DAT_8007BCCC`, written `8` when `op0 & 2`, else `0` when `op0 & 4`,
    /// else `2` (`0x801DFD90..0x801DFDBC`).
    pub effect_kind: i16,
    /// The op `0x4C 0x12` tint (`DAT_8007BCB8/B9/BA`, neutral operand
    /// `0x80`, stored normalized; ramp via `FUN_8003C5F0`). Every field
    /// scene `P1[0]`'s `0x52F` arrival arm drops it to `0` and ramps it back
    /// over 68 frames. Its one retail reader is the fog particle update
    /// `FUN_8003F3FC`: it fades the fog sheets, not the frame. Every field
    /// init stores the neutral `0x80` over it (`0x801D69E0..0x801D69F0`).
    /// Stepped once per [`crate::world::World::tick`]; dropped once neutral.
    pub tint: Option<legaia_engine_system::fade::SceneTintRamp>,
    /// Screen-effect widget host (the PROT-0900 mask / sprite / panel /
    /// letterbox family), driven by the field-VM op `0x43` sub-ops
    /// `0x10`/`0x11`/`0x13`/`0x14`/`0x15` - the ending-scene widget
    /// path. See [`legaia_engine_effects::screen_fx`].
    pub fx: legaia_engine_effects::screen_fx::ScreenFxHost,
    /// The current frame's widget draw list, refreshed by the Field /
    /// Cutscene tick while any widget is live ([`crate::world::World::tick_screen_fx`]).
    /// Renderers composite these 2D overlays above the scene.
    pub fx_frame: legaia_engine_effects::screen_fx::ScreenFxFrame,
    /// The live cinematic bar emitter (field-VM op `0x43` sub-`0xC`, retail
    /// template `0x801F2858` / tick `FUN_801DD784`). One at a time, because
    /// its spawner is the one op that allocates it and its envelope retires
    /// itself; [`crate::world::World::tick_field_timer_actors`] steps it and
    /// [`crate::world::ScreenFxState::cinematic_bar`] is what the two hosts draw from.
    pub(crate) cinematic_bars: Option<legaia_engine_field::field_actor_timers::ShutterBars>,
    /// Where the lead's own primitives end inside an ordering-table entry on
    /// the frame the host last drew by entry, as a fraction of the entry
    /// (`camera_frame::prim_link_entries`; the native renderer's
    /// `link_first_rank_place`). The lead's drop-shadow cells link there,
    /// straight after its body ([`crate::world::World::field_drop_shadows`]).
    /// `None` while the host does not draw the field by entry. A draw-side
    /// note: no simulation reads it.
    pub link_lead_place: Option<f32>,
    /// Where each drawn placement's own primitives end inside an entry on
    /// that frame, by placement slot: the place its drop-shadow cells link
    /// at, straight after its body, as the lead's do. Empty while the host
    /// does not draw the field by entry. A draw-side note: no simulation
    /// reads it.
    pub link_placement_places: Vec<(u8, f32)>,
    /// This frame's bar height in scanlines, republished every tick so a
    /// renderer reads a value rather than re-stepping the envelope.
    pub cinematic_bar: i16,
    /// The live screen frames field-VM op `43 0D` / `43 0F` spawned
    /// (template `0x801F2870`, tick `FUN_801DD9D4`), oldest first; op `43 0E`
    /// retires the first (`FUN_8003CF04` keyed on the handler, then `+0x10
    /// |= 8`), and a scene load's pool reset drops them all. Drawn by
    /// `legaia_render_kernels::screen_prim::screen_frame_prims`.
    pub screen_frames: Vec<ScreenFrame>,
    /// The field frame's **clear colour**: the `r0 / g0 / b0` bytes of both
    /// draw environments (`0x8007BF5D..5F` and the `+0x74` mirror), which
    /// `PutDrawEnv` fills the frame with wherever no primitive lands. The MAN
    /// loader zeroes it on every scene load (`FUN_8003AEB0`,
    /// `0x8003B470..0x8003B48C`); op `4C 13` and the move VM's extension op
    /// `0x3C` set it - see [`Self::set_clear_colour`].
    pub clear_rgb: [u8; 3],
    /// A live op-`4C 13` ramp of [`Self::clear_rgb`].
    pub clear_ramp: Option<ClearColourRamp>,
    /// The field light the light-source TMD rows shade through - retail's
    /// angle trio `_DAT_8007B780..84` and back colour `_DAT_8007B788`.
    /// Every scene load resets it ([`FieldLight::SCENE_LOAD`],
    /// `FUN_8003AEB0`); op `4C 8A` sets it. See
    /// [`legaia_render_kernels::field_light`].
    ///
    /// [`FieldLight::SCENE_LOAD`]: legaia_render_kernels::field_light::FieldLight::SCENE_LOAD
    pub field_light: legaia_render_kernels::field_light::FieldLight,
}

/// One ramp of the field clear colour ([`ScreenFxState::set_clear_colour`]).
///
/// The op (`0x801E0D6C..0x801E0EAC` in `FUN_801DE840`) stores its three
/// colour bytes into `0x8007B636 / 35 / 34` and, with a zero frame count
/// (`LE_u16` of operand bytes 4..5), straight into both draw environments'
/// `r0 / g0 / b0`; otherwise it schedules one `FUN_8003C5F0` slot job per
/// byte from the live value to the new one over that many frames. `teien`
/// `P1[0]` sets `4C 13 14 30 6C` - the garden's sea blue behind the walls -
/// and `town01` its cave brown `(60, 40, 20)` inside the cliff region.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClearColourRamp {
    pub start: [u8; 3],
    pub end: [u8; 3],
    pub total: u16,
    pub elapsed: u16,
}

impl ClearColourRamp {
    /// The colour after [`Self::elapsed`] frames, landing exactly on `end`.
    pub fn value(&self) -> [u8; 3] {
        if self.elapsed >= self.total || self.total == 0 {
            return self.end;
        }
        let mut out = [0u8; 3];
        for (i, o) in out.iter_mut().enumerate() {
            let (a, b) = (i32::from(self.start[i]), i32::from(self.end[i]));
            *o = (a + (b - a) * i32::from(self.elapsed) / i32::from(self.total)) as u8;
        }
        out
    }
}

impl ScreenFxState {
    /// Set the field clear colour now (`frames == 0`) or ramp it there from
    /// its live value: op `4C 13`, and the move VM's extension op `0x3C`,
    /// whose arm (`0x801D48FC..0x801D4A38` in `FUN_801D362C`) stores the same
    /// two triples and installs the same `FUN_8003C5F0` jobs. `jou`'s stager
    /// record runs the pair `(72, 72, 72)` at once, then `(0, 0, 0)` over 34
    /// frames on every heartbeat while flag `0x6DF` is up.
    pub fn set_clear_colour(&mut self, end: [u8; 3], frames: u16) {
        if frames == 0 {
            self.clear_rgb = end;
            self.clear_ramp = None;
        } else {
            self.clear_ramp = Some(ClearColourRamp {
                start: self.clear_rgb,
                end,
                total: frames,
                elapsed: 0,
            });
        }
    }

    pub fn new() -> Self {
        Self {
            fade: None,
            fade_spawn_step: 0,
            module_fades: Vec::new(),
            menu_return_lift: None,
            module_fades_next_pass: Vec::new(),
            effect_tween_slot: None,
            effect_target_rgb: [0; 3],
            effect_blend: 0,
            effect_kind: 0,
            tint: None,
            fx: Default::default(),
            fx_frame: Default::default(),
            cinematic_bars: None,
            screen_frames: Vec::new(),
            cinematic_bar: 0,
            link_lead_place: None,
            link_placement_places: Vec::new(),
            clear_rgb: [0; 3],
            field_light: legaia_render_kernels::field_light::FieldLight::SCENE_LOAD,
            clear_ramp: None,
        }
    }

    /// The pass's fade step takes in the fades a stager call spawned on the
    /// pass before ([`Self::module_fades_next_pass`]), ahead of the step.
    pub(crate) fn join_next_pass_fades(&mut self) {
        self.module_fades.append(&mut self.module_fades_next_pass);
    }
}

impl Default for ScreenFxState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clear_colour_ramp_lands_on_its_end() {
        let mut r = ClearColourRamp {
            start: [0, 0, 0],
            end: [20, 48, 108],
            total: 4,
            elapsed: 0,
        };
        assert_eq!(r.value(), [0, 0, 0]);
        r.elapsed = 2;
        assert_eq!(r.value(), [10, 24, 54]);
        r.elapsed = 4;
        assert_eq!(r.value(), [20, 48, 108]);
    }
}

/// One screen frame actor (`FUN_801DE7BC`'s writes, `0x801DE7BC..`): the band
/// width `+0x72`, the colour `+0xB8 / +0xBA / +0xBC`, and the OT entry
/// `+0x50` (`3` for `43 0D`, `0` for `43 0F`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenFrame {
    pub width: u8,
    pub rgb: [u8; 3],
    pub ot: u8,
}

impl ScreenFrame {
    /// The spawn's stores: `(width, r, g, b)` in `a0..a3` and the OT entry as
    /// the fifth argument, each written as a halfword of the bytes the op
    /// carries.
    ///
    /// PORT: FUN_801DE7BC
    pub fn spawn(width: u8, rgb: [u8; 3], ot: u8) -> Self {
        ScreenFrame { width, rgb, ot }
    }
}

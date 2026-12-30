//! The [`BattleIntro`] session: construction, arming, capture landing and accessors.

use super::*;
use crate::battle_intro_styles as styles;
use crate::battle_intro_styles::{IntroFade, IntroStyle, PARTICLE_TICK_A, PARTICLE_TICK_B};
use crate::battle_intro_swirl as swirl;
use crate::battle_intro_swirl::SwirlMesh;
use crate::battle_intro_tiles as tiles;
use crate::battle_intro_tiles::TileGrid;
use crate::battle_intro_transition::IntroQuad;
use crate::screen_prim::ScreenPrim;
use crate::vram_capture::{CaptureOpts, FIELD_CAPTURE_CLEARS};
use psx_tim::Vram;

/// The per-style working set, one variant per [`IntroStyle`].
#[derive(Debug, Clone)]
pub(super) enum WorkingSet {
    Particles {
        grid: Vec<crate::battle_intro_particles::IntroParticle>,
        style: &'static styles::ParticleTickStyle,
    },
    Tiles(Box<TileGrid>),
    Curtain(IntroQuadTable),
    Swirl {
        mesh: Box<SwirlMesh>,
        prev_clock: i32,
    },
}

/// What one emitted frame produced.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct IntroFrame {
    /// The primitives, already in the OT buckets retail links them at. Empty
    /// for a style whose packet builder is not ported.
    pub prims: Vec<ScreenPrim>,
    /// Whether the style's own geometry reached [`Self::prims`] this frame, as
    /// against the frame carrying only the fade quad (or nothing).
    pub style_drawn: bool,
    /// The fade the second tail switch resolved, if its ramp has started.
    pub fade: Option<IntroFade>,
}

/// The move-VM parts the transition's init seats beside its style.
///
/// Every arm of the style switch in the init `FUN_801CE8CC`
/// (`0x801CED58..0x801CF10C`) seats one or more draw-kind-4 parts through
/// the SCUS stager `FUN_80021B04`, out of records in the intro overlay's own
/// image: the scatter style's starburst, the spin-up and swirl styles' discs,
/// the shatter's ring. They live in the field actor list, tick with every
/// other part (`FUN_80021DF4`) and draw through the actor walk
/// `FUN_8001ADA4` - none of the style bodies `FUN_801CF5BC` calls emits them.
/// Running them needs the move VM and the procedural mesh builder
/// `FUN_80028158`, which sit above this crate, so the session holds them
/// behind this seam (`legaia_engine_effects::battle_intro_parts` implements
/// it).
pub trait IntroPartRuntime: Send + Sync {
    /// One retail frame of every live part's tick at `frame_step`
    /// (`DAT_1F800393`).
    fn step(&mut self, frame_step: u8);
    /// Append the live parts' primitives for this frame.
    fn emit(&self, prims: &mut Vec<ScreenPrim>);
    /// A boxed copy (the session is `Clone`).
    fn clone_box(&self) -> Box<dyn IntroPartRuntime>;
}

impl Clone for Box<dyn IntroPartRuntime> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

/// The field-to-battle transition's per-frame emitter.
///
/// One is armed when the encounter session enters its `Transition` phase and
/// dropped when it leaves. It owns the style's working set and its own copy of
/// the clock; the clock is **synchronised** from the live transition entity
/// each frame rather than free-running, so the emitter can never drift from
/// the state machine that decides when the battle actually opens.
#[derive(Clone)]
pub struct BattleIntro {
    pub(super) style: IntroStyle,
    pub(super) sub_style: i32,
    pub(super) set: WorkingSet,
    pub(super) clock: i16,
    pub(super) total_duration: i32,
    /// The VRAM page with the captured field frame blitted into it, `None`
    /// until [`BattleIntro::land_capture_rgba`] runs. Owned here rather than
    /// written back into the host's page because the capture is transient: it
    /// exists for the transition and the field base must survive it unedited.
    pub(super) captured: Option<Vram>,
    /// A capture landed since [`BattleIntro::refresh_captured_page`] last ran,
    /// so the host's uploaded copy is stale.
    upload_pending: bool,
    /// Read the capture's RGBA rows bottom-up (WebGL `readPixels` order).
    capture_flip_y: bool,
    /// The field-character texture pack (PROT 0874 §2), whose **entry 0** is
    /// the tile shatter's shade page: a 256x256 4bpp TIM at `(448, 0)` with
    /// its 16-CLUT block landing as a 256x1 strip on row 473. Retail keeps it
    /// resident for the whole field session; the engine's field VRAM
    /// deliberately does not (its extra pages would clobber rects the town
    /// meshes sample), so the capture re-lands it in the **cloned** page the
    /// transition draws against. `None` = no disc access; the shade faces
    /// then sample whatever the base page holds.
    shade_pack: Option<legaia_actor_formats::field_char_textures::FieldCharTextures>,
    /// The captured page lifted out of
    /// [`crate::vram_capture::FIELD_CAPTURE_PAGE`] as a plain `320 x 256`
    /// halfword image (the frame sits four rows down in it), so the curtain's column pass can sample it
    /// while the same page is being written. Empty for every other style.
    pub(super) capture_src: Vec<u16>,
    /// This frame's **column**-pass quads, held between [`BattleIntro::tick`]
    /// (which builds them) and [`BattleIntro::refresh_captured_page`] (which
    /// rasterises them into the intermediate). Only the curtain fills it - see
    /// the module docs on why these never reach the screen.
    pub(super) pending_columns: Vec<IntroQuad>,
    /// This frame's **row**-pass quads, kept alongside their on-screen
    /// emission so [`BattleIntro::refresh_captured_page`] can also land them in
    /// the CPU display model the trail decays. Only the curtain fills it.
    pub(super) pending_rows: Vec<IntroQuad>,
    /// This frame's spin-up particle and ring primitives, held between
    /// [`BattleIntro::tick`] (which emits them) and
    /// [`BattleIntro::refresh_captured_page`] (which lands them in the CPU
    /// display model the next frame draws over). Only the two particle styles
    /// fill it.
    pub(super) pending_particles: Vec<crate::screen_prim::ScreenPrim>,
    /// The scatter style's screen washes the steps since the last
    /// [`BattleIntro::refresh_captured_page`] armed, as a 5-bit-channel step
    /// ([`SCATTER_DISPLAY_DECAY_5`] each), which the refresh takes off the
    /// display model before this frame's particles land.
    pub(super) pending_wash_5: u16,
    /// The frame step of each curtain frame drawn since the display model last
    /// advanced ([`BattleIntro::update_curtain_display_trail`]).
    pub(super) pending_curtain_steps: Vec<u8>,
    /// The curtain's intermediate ([`FIELD_CAPTURE_ROWS`] content) as a
    /// persistent buffer: retail never clears it - `FUN_801D1D9C` decays it by
    /// [`CURTAIN_MIDPASS_DECAY_5`] each frame before the column strips draw.
    /// Empty for every other style.
    pub(super) intermediate: Vec<u16>,
    /// The CPU model of the transition's display buffer: seeded from the field
    /// capture (retail's init lands the drawn frame in both display buffers),
    /// decayed by [`CURTAIN_DISPLAY_DECAY_5`] times the step each frame (the
    /// re-armed `0x80808` wash), and overdrawn with each frame's row strips. Uploaded
    /// into [`CURTAIN_TRAIL_RECT`] *before* the rows land, so the on-screen
    /// trail quads show exactly what retail's undrawn gaps show. Empty for
    /// every other style.
    pub(super) display_accum: Vec<u16>,
    /// The other display buffer ([`BattleIntro::update_spinup_display`],
    /// [`BattleIntro::update_curtain_display_trail`]): retail double-buffers the
    /// display, so the model keeps both and swaps them each drawn frame.
    /// Empty for every other style.
    pub(super) display_accum_back: Vec<u16>,
    /// Particle-style frames drawn since the display model last advanced.
    pub(super) pending_display_frames: u16,
    /// The clock [`BattleIntro::advance_to`] last stepped to and the frame it
    /// emitted there.
    pub(super) last_frame: Option<(i16, IntroFrame)>,
    /// See [`BattleIntro::hold_field`].
    pub(super) field_held: bool,
    /// See [`BattleIntro::style_opened`].
    pub(super) style_opened: bool,
    /// Where [`BattleIntro::draw_pass`]'s next frame stands on the clock.
    pub(super) pass_clock: i16,
    /// The parts the init seated beside the style ([`IntroPartRuntime`]),
    /// `None` for an emitter armed without them.
    pub(super) parts: Option<Box<dyn IntroPartRuntime>>,
    /// Widescreen (draw-only, not retail): the tile shatter's extra columns
    /// past each side of the retail grid
    /// ([`tiles::seed_margin_tiles`]), left then right. Empty for every
    /// other style. They tick beside the retail grid on the same clock and
    /// draw only while [`Self::view_extra`] is non-zero.
    pub(super) margin_tiles: Vec<TileGrid>,
    /// Widescreen (draw-only, not retail): the particle styles' extra
    /// columns past each side of the retail grid
    /// ([`crate::battle_intro_particles::seed_margin_particles`]), left then
    /// right. Empty for every other style; they tick on the retail grid's
    /// clock and draw only while [`Self::view_extra`] is non-zero.
    pub(super) margin_particles: Vec<Vec<crate::battle_intro_particles::IntroParticle>>,

    /// The wash the scatter style has taken off the display so far, in
    /// 5-bit steps, for the margins' picture under the patches
    /// ([`Self::margin_backdrop_prims`]).
    pub(super) margin_wash_5: u16,
    /// The particle styles' display past each side of the column
    /// ([`super::margin_display`]). Empty at 4:3.
    pub(super) margin_display: super::margin_display::MarginDisplay,
    /// Widescreen: the stage pixels the host's view shows past each side of
    /// the 320-pixel display ([`BattleIntro::set_view_widen`]). `0` (4:3)
    /// draws exactly retail's frame; a wider view widens the draw-side
    /// screen rejects and draws the margin tiles.
    pub(super) view_extra: i16,
}

/// Whether the captured page holds the grey patch the rays sample
/// ([`crate::system_patch`]): under the GTE's fixed-point placement, where the
/// packets draw as retail's do. Elsewhere they draw as flat quads.
pub fn patch_is_captured() -> bool {
    legaia_engine_camera::psx_camera::fixed_point()
}

impl BattleIntro {
    /// Arm the emitter for `style`.
    ///
    /// `sub_style` is `DAT_801D2464` - it selects the tile seeder's arm and
    /// the scatter style's fade depth. `table` is only consulted by
    /// [`IntroStyle::Curtain`]. `env` supplies the trig / sqrt / PRNG the
    /// seeders call; the two particle styles and the tiles need it, the
    /// curtain does not. `_trig` is kept as the documented seam for a host
    /// carrying the real `_DAT_8007B7F8` / `_DAT_8007B81C` tables, but the
    /// swirl mesh is currently built from [`SwirlTables`] - the packet's
    /// texel math pins the phase, and the host convention is its transpose.
    pub fn new(
        style: IntroStyle,
        sub_style: i32,
        total_duration: i32,
        table: IntroQuadTable,
        env: &mut dyn crate::battle_intro_particles::ParticleEnv,
        _trig: &mut dyn swirl::SwirlTrig,
        tile_corners: [i32; 4],
    ) -> Self {
        use crate::battle_intro_particles as particles;
        let set = match style {
            IntroStyle::ScatterParticles | IntroStyle::SpinUpParticles => {
                let (seed, tick) = if style == IntroStyle::ScatterParticles {
                    (&particles::STYLE_CFBB4, &PARTICLE_TICK_A)
                } else {
                    (&particles::STYLE_D0164, &PARTICLE_TICK_B)
                };
                let grid = match particles::seed_particle_grid(seed, true, env) {
                    particles::SeedOutcome::Seeded(g) => g,
                    particles::SeedOutcome::OutOfMemory => Vec::new(),
                };
                WorkingSet::Particles { grid, style: tick }
            }
            IntroStyle::TileShatter => {
                let sub = match sub_style {
                    0 => tiles::TileSubStyle::NegSpinRandomDelay,
                    1 => tiles::TileSubStyle::PosSpinRandomDelay,
                    2 => tiles::TileSubStyle::RadialDelayWithTumble,
                    _ => tiles::TileSubStyle::None,
                };
                match tiles::seed_tile_grid(sub, true, tile_corners, env) {
                    tiles::TileSeedOutcome::Seeded(g) => WorkingSet::Tiles(g),
                    tiles::TileSeedOutcome::OutOfMemory => WorkingSet::Tiles(Box::new(TileGrid {
                        vertices: Vec::new(),
                        tiles: Vec::new(),
                    })),
                }
            }
            IntroStyle::Curtain => WorkingSet::Curtain(table),
            // The mesh is built with the module's own [`SwirlTables`] rather
            // than the host's `trig`: the packet's texel math pins the x
            // table as sine-phased (see `SwirlTables`), while the host's
            // convention - shared with the particle seeders - is the
            // transpose. The parameter stays because the trait is the
            // documented seam and a future host may carry the real tables.
            IntroStyle::Swirl => match swirl::build_swirl_mesh(true, &mut SwirlTables) {
                swirl::SwirlBuildOutcome::Built(mesh) => WorkingSet::Swirl {
                    mesh,
                    prev_clock: 0,
                },
                swirl::SwirlBuildOutcome::OutOfMemory => WorkingSet::Swirl {
                    mesh: Box::new(SwirlMesh {
                        bands: [Default::default(); swirl::BANDS],
                        vertices: Vec::new(),
                        texels: Vec::new(),
                    }),
                    prev_clock: 0,
                },
            },
        };
        Self {
            style,
            sub_style,
            set,
            clock: 0,
            total_duration,
            captured: None,
            upload_pending: false,
            capture_flip_y: false,
            shade_pack: None,
            capture_src: Vec::new(),
            pending_columns: Vec::new(),
            pending_rows: Vec::new(),
            pending_particles: Vec::new(),
            pending_wash_5: 0,
            intermediate: Vec::new(),
            display_accum: Vec::new(),
            display_accum_back: Vec::new(),
            pending_curtain_steps: Vec::new(),
            pending_display_frames: 0,
            last_frame: None,
            field_held: false,
            style_opened: false,
            pass_clock: 0,
            parts: None,
            margin_tiles: Vec::new(),
            margin_particles: Vec::new(),
            margin_wash_5: 0,
            margin_display: Default::default(),
            view_extra: 0,
        }
    }

    /// Attach the parts the init seated beside the style
    /// ([`IntroPartRuntime`]).
    pub fn with_parts(mut self, parts: Option<Box<dyn IntroPartRuntime>>) -> Self {
        self.parts = parts;
        self
    }

    /// Seed the tile shatter's widescreen margin columns
    /// ([`tiles::seed_margin_tiles`], draw-only, not retail) from their own
    /// stream `seed` - never the seeder env [`Self::new`] drew the retail
    /// grid from, whose draw count is the transition's
    /// (`intro_seeder_draws`). A no-op for every other style.
    pub fn with_margin_tiles(mut self, corner_offsets: [i32; 4], seed: u32) -> Self {
        if self.style != IntroStyle::TileShatter {
            return self;
        }
        let sub = match self.sub_style {
            0 => tiles::TileSubStyle::NegSpinRandomDelay,
            1 => tiles::TileSubStyle::PosSpinRandomDelay,
            2 => tiles::TileSubStyle::RadialDelayWithTumble,
            _ => tiles::TileSubStyle::None,
        };
        let mut env = crate::battle_intro_particles::IntroEnv::new(seed);
        self.margin_tiles = [tiles::MarginSide::Left, tiles::MarginSide::Right]
            .map(|side| {
                tiles::seed_margin_tiles(
                    sub,
                    side,
                    tiles::MARGIN_MAX_COLS,
                    corner_offsets,
                    &mut env,
                )
            })
            .into();
        self
    }

    /// Seed the particle styles' widescreen margin columns
    /// ([`crate::battle_intro_particles::seed_margin_particles`], draw-only,
    /// not retail) from their own stream `seed`, as
    /// [`Self::with_margin_tiles`] seeds the shatter's. A no-op for every
    /// other style.
    pub fn with_margin_particles(mut self, seed: u32) -> Self {
        use crate::battle_intro_particles as particles;
        let style = match self.style {
            IntroStyle::ScatterParticles => &particles::STYLE_CFBB4,
            IntroStyle::SpinUpParticles => &particles::STYLE_D0164,
            _ => return self,
        };
        let mut env = particles::IntroEnv::new(seed);
        self.margin_particles = [tiles::MarginSide::Left, tiles::MarginSide::Right]
            .map(|side| {
                particles::seed_margin_particles(
                    style,
                    side,
                    particles::MARGIN_PARTICLE_COLS,
                    &mut env,
                )
            })
            .into();
        self
    }

    /// Attach the field-character texture pack whose entry 0 is the shade
    /// page (see the `shade_pack` field). Only the tile shatter consults it.
    pub fn with_shade_pack(
        mut self,
        pack: Option<legaia_actor_formats::field_char_textures::FieldCharTextures>,
    ) -> Self {
        self.shade_pack = pack;
        self
    }

    /// Arm the emitter for the battle about to open - the one arming both
    /// play hosts run. The style is not a host choice: `select_intro_style`
    /// ports the intro overlay's own init block over `inputs` (the host
    /// resolves them through `SceneHost::battle_intro_style_inputs`).
    ///
    /// `overlay_0979` is the raw PROT 0979 entry: relocated to its load base
    /// ([`intro_overlay_as_loaded`]) it carries the curtain's descriptor
    /// table and the tile seeder's corner table, each with its disc-free
    /// fallback ([`IntroQuadTable::neutral`], [`DEFAULT_TILE_CORNERS`]).
    /// `field_char_textures` is the raw field-character texture pack, whose
    /// entry 0 is the shade page the shatter's side faces sample. The
    /// particle env and the (unused) trig seam both seed from `rng_seed`, the
    /// world RNG word the transition's init drew from
    /// (`BattleState::intro_rand_state`).
    pub fn arm_for_battle(
        inputs: &crate::battle_intro_styles::IntroStyleInputs,
        total_duration: i32,
        overlay_0979: Option<&[u8]>,
        field_char_textures: Option<&[u8]>,
        rng_seed: u32,
    ) -> Self {
        use crate::battle_intro_particles::IntroEnv;
        let choice = crate::battle_intro_styles::select_intro_style(inputs);
        let overlay = overlay_0979.and_then(intro_overlay_as_loaded);
        let table = overlay
            .as_ref()
            .and_then(|(img, base)| IntroQuadTable::parse_overlay(img, *base))
            .unwrap_or_else(IntroQuadTable::neutral);
        let corners = overlay
            .as_ref()
            .and_then(|(img, base)| parse_tile_corner_table(img, *base))
            .unwrap_or(DEFAULT_TILE_CORNERS);
        let shade = field_char_textures
            .and_then(|b| legaia_actor_formats::field_char_textures::parse(b).ok());
        let mut env = IntroEnv::new(rng_seed);
        let mut trig = IntroEnv::new(rng_seed);
        Self::new(
            choice.style,
            choice.sub_style,
            total_duration,
            table,
            &mut env,
            &mut trig,
            corners,
        )
        .with_shade_pack(shade)
        // A stream of its own for the widescreen margins: the world word
        // with its bits turned over, so each fight's margins differ.
        .with_margin_tiles(corners, rng_seed.rotate_left(16) ^ 0x5A5A_A5A5)
        .with_margin_particles(rng_seed.rotate_left(16) ^ 0x5A5A_A5A5)
    }

    /// `DAT_801D2464`, the sub-style the emitter was armed with.
    pub fn sub_style(&self) -> i32 {
        self.sub_style
    }

    /// The style this emitter is running.
    pub fn style(&self) -> IntroStyle {
        self.style
    }

    /// Whether the field frame has already been landed in VRAM. The capture is
    /// a one-shot: retail stashes the frame once as the transition arms and
    /// every subsequent frame samples that copy, which is exactly why the
    /// strips keep showing the field after the field has stopped being drawn.
    pub fn needs_capture(&self) -> bool {
        self.captured.is_none()
    }

    /// Whether the style (or one of the init's parts) has put geometry on
    /// screen yet. Its first pass never does.
    pub fn style_opened(&self) -> bool {
        self.style_opened
    }

    /// Whether the live field still stands on screen for the transition
    /// ([`Self::hold_field`]).
    pub fn field_held(&self) -> bool {
        self.field_held
    }

    /// Keep the live field on screen in place of the transition. It draws from
    /// the scene's own VRAM: the capture stands on rects its textures use.
    pub fn hold_field(&mut self, held: bool) {
        self.field_held = held;
    }

    /// The page the frame draws from in place of the scene's VRAM: the
    /// captured one, unless the field is held.
    pub fn shown_vram(&self) -> Option<&Vram> {
        self.captured_vram().filter(|_| !self.field_held)
    }

    /// The captured page, once [`BattleIntro::land_capture_rgba`] has run.
    pub fn captured_vram(&self) -> Option<&Vram> {
        self.captured.as_ref()
    }

    /// The captured page's rows a write touched since the last call
    /// (`Vram::take_touched_rows`): what a host mirroring the page re-sends.
    /// `None` with no page or no write.
    pub fn take_captured_touched_rows(&mut self) -> Option<(usize, usize)> {
        self.captured.as_mut()?.take_touched_rows()
    }

    /// This frame's curtain **column**-pass quads - the half that renders the
    /// intermediate rather than the display. Empty for every other style, and
    /// between the tick and the next one for a style that emitted none.
    pub fn pending_column_quads(&self) -> &[IntroQuad] {
        &self.pending_columns
    }

    /// Land the one-shot field-frame capture: blit the drawn frame (an RGBA8
    /// readback, any resolution - it is point-sampled down) into the rects
    /// [`capture_rects_for`] names - [`crate::vram_capture::FIELD_CAPTURE_LAND`]
    /// inside the column page for every style, since no style samples the
    /// rows rect (see the module docs) - after clearing the page around it as
    /// retail's init does ([`FIELD_CAPTURE_CLEARS`]). The mask
    /// bit is set, so a black field pixel samples as opaque black rather than
    /// as a transparent hole.
    ///
    /// `base` is the scene's own VRAM, which is **cloned** rather than edited:
    /// the capture is transient and the host's pristine page has to survive
    /// the transition. A second call is a no-op - retail stashes the frame
    /// once as the transition arms.
    ///
    /// `flip_y` reads the source bottom-up - WebGL's `readPixels` returns
    /// rows in that order, the native `capture_rgba` readback is top-down.
    ///
    /// How a host obtains the RGBA frame is the one genuinely renderer-bound
    /// step of this module and stays with each host: the native window's
    /// `capture_rgba` re-render, the play page's `gl.readPixels`.
    pub fn land_capture_rgba(&mut self, rgba: &[u8], width: u32, height: u32, base: &Vram) {
        self.land_capture(rgba, width, height, base, patch_is_captured());
    }

    /// [`Self::land_capture_rgba`] with the process-wide switch it reads named:
    /// `patched` is [`patch_is_captured`].
    fn land_capture(&mut self, rgba: &[u8], width: u32, height: u32, base: &Vram, patched: bool) {
        if self.captured.is_some() {
            return;
        }
        let style = self.style;
        let shade = if style == IntroStyle::TileShatter {
            self.shade_pack.as_ref()
        } else {
            None
        };
        let page = self.captured.insert(base.clone());
        // Retail's init ORs the mask bit over every pixel of the readback
        // (`0x801CEBF8..0x801CEC30`), whatever the display held, so a moved
        // particle's semi-transparent packet adds wherever it lands: on
        // `map03` a walked fight's scatter brightens to yellow where its
        // patches cross.
        let opts = CaptureOpts { set_mask_bit: true };
        // Retail's init clears the page around its capture to `0x0000`
        // (transparent): the rows above the frame, the rows below it and the
        // strip past the right edge (`FIELD_CAPTURE_CLEARS`). A texel
        // coordinate that reaches past the frame then reads as a hole, not as
        // whatever the scene left in VRAM there.
        for r in FIELD_CAPTURE_CLEARS {
            let zeros = vec![0u8; usize::from(r.w) * usize::from(r.h) * 2];
            page.write_block(r.x, r.y, r.w, r.h, &zeros);
        }
        let blit = if self.capture_flip_y {
            crate::vram_capture::blit_bottom_up_rgba_into_vram
        } else {
            crate::vram_capture::blit_rgba_into_vram
        };
        for rect in capture_rects_for(style) {
            blit(rgba, width, height, page, *rect, opts);
        }
        if patched {
            let r = crate::vram_capture::FIELD_CAPTURE_UNDRAWN;
            let zeros = vec![0u8; usize::from(r.w) * usize::from(r.h) * 2];
            page.write_block(r.x, r.y, r.w, r.h, &zeros);
            // The starburst's packets sample it.
            crate::system_patch::stand(page);
        }
        // The shade page + its row-473 CLUT strip (see `shade_pack`). Entry
        // 0 only: the pack's character-atlas entries are already in the
        // base page via the host's field upload, and its other shared pages
        // land on rects the scene meshes sample.
        if let Some(pack) = shade {
            let mut entry0 = pack.clone();
            entry0.textures.retain(|t| t.index == 0);
            entry0.upload_to_vram(page, false);
        }
        if matches!(
            style,
            IntroStyle::Curtain
                | IntroStyle::SpinUpParticles
                | IntroStyle::ScatterParticles
                | IntroStyle::Swirl
        ) {
            self.capture_src = lift_capture_src(page);
        }
        self.upload_pending = true;
    }

    /// Widescreen (draw-only, not retail): the host's 3D view is `widen`
    /// times the 320-pixel display's width (`>= 1`). The draw-side screen
    /// rejects (the depth-cue leaf's off-screen test, the particle styles'
    /// corner bound) take the view's edges instead of the display's, and the
    /// tile shatter draws its margin columns. At `1` every frame is retail's.
    /// Logic never reads the emitter, so the widening changes no game state.
    pub fn set_view_widen(&mut self, widen: f32) {
        self.view_extra = if widen.is_finite() && widen > 1.0 {
            (160.0 * (widen - 1.0)).ceil().min(f32::from(i16::MAX / 4)) as i16
        } else {
            0
        };
    }

    /// The stage pixels the view shows past each side of the display
    /// ([`Self::set_view_widen`]).
    pub fn view_extra(&self) -> i16 {
        self.view_extra
    }

    /// [`Self::land_capture_rgba`] of a frame drawn `widen` times the
    /// display's width (widescreen): the frame's centred 4:3 column is what
    /// lands in the retail capture rects - under the horizontal-plus view
    /// that column *is* the display, so every style samples the texels it
    /// samples at 4:3 - and, for the tile shatter, the parts past the column
    /// land in the margin pages its margin columns sample
    /// ([`tiles::margin_page_rect`]), so the whole widened picture breaks
    /// apart. `widen <= 1` is [`Self::land_capture_rgba`] exactly.
    pub fn land_capture_rgba_widened(
        &mut self,
        rgba: &[u8],
        width: u32,
        height: u32,
        base: &Vram,
        widen: f32,
    ) {
        if !(widen.is_finite() && widen > 1.0) || width == 0 || height == 0 {
            self.land_capture_rgba(rgba, width, height, base);
            return;
        }
        if self.captured.is_some() || rgba.len() < (width * height * 4) as usize {
            return;
        }
        let col_w = ((width as f32 / widen).round() as u32).clamp(1, width);
        let x0 = (width - col_w) / 2;
        let row = width as usize * 4;
        let mut column = Vec::with_capacity(col_w as usize * height as usize * 4);
        for r in 0..height as usize {
            let at = r * row + x0 as usize * 4;
            column.extend_from_slice(&rgba[at..at + col_w as usize * 4]);
        }
        self.land_capture_rgba(&column, col_w, height, base);
        if self.margin_tiles.is_empty() && self.margin_particles.is_empty() {
            return;
        }
        let flip = self.capture_flip_y;
        let Some(page) = self.captured.as_mut() else {
            return;
        };
        let stage_px = col_w as f32 / f32::from(crate::vram_capture::PSX_SCREEN_WIDTH);
        for side in [tiles::MarginSide::Left, tiles::MarginSide::Right] {
            let tpage = if self.margin_tiles.is_empty() {
                crate::battle_intro_particles::margin_particle_tpage(side)
            } else {
                tiles::margin_tpage(side)
            };
            let rect = tiles::margin_page_rect(tpage, tiles::MARGIN_MAX_COLS);
            // The whole page clears first, as retail's init clears around
            // its own capture: a texel past the landed frame is a hole.
            let page_y = rect.y - crate::vram_capture::FIELD_CAPTURE_V_OFFSET;
            page.write_block(rect.x, page_y, 256, 256, &vec![0u8; 256 * 256 * 2]);
            let first_stage_x = match side {
                tiles::MarginSide::Left => -i32::from(rect.w),
                tiles::MarginSide::Right => i32::from(crate::vram_capture::PSX_SCREEN_WIDTH),
            };
            let mut words = Vec::with_capacity(usize::from(rect.w) * usize::from(rect.h));
            for r in 0..u32::from(rect.h) {
                let sy = (r * height / u32::from(rect.h)).min(height - 1);
                let sy = if flip { height - 1 - sy } else { sy } as usize;
                for c in 0..i32::from(rect.w) {
                    let stage_x = (first_stage_x + c) as f32 + 0.5;
                    let sx = (x0 as f32 + stage_x * stage_px)
                        .floor()
                        .clamp(0.0, (width - 1) as f32) as usize;
                    let off = sy * row + sx * 4;
                    words.push(crate::vram_capture::rgb8_to_bgr555(
                        rgba[off],
                        rgba[off + 1],
                        rgba[off + 2],
                        true,
                    ));
                }
            }
            page.write_block(rect.x, rect.y, rect.w, rect.h, bytemuck::cast_slice(&words));
        }
    }

    /// Read the capture bottom-up when it lands (see
    /// [`BattleIntro::land_capture_rgba`]).
    pub fn with_flipped_capture(mut self) -> Self {
        self.capture_flip_y = true;
        self
    }

    /// Bring the transition's private VRAM page up to date for this frame, and
    /// say whether the host has to re-upload it.
    ///
    /// The per-frame half of what was one job with the capture: for the
    /// curtain, the column pass is rasterised into [`FIELD_CAPTURE_ROWS`],
    /// which is what its row pass samples - retail's own two-pass structure,
    /// not a port convenience (see the module docs) - and the display-trail
    /// model advances. Call it once per emitter tick, **after**
    /// [`BattleIntro::land_capture_rgba`] on the frame the capture arrives.
    ///
    /// Returns `Some(page)` on any frame whose contents changed - the capture
    /// frame for every style, and every drawn frame for the curtain. `None`
    /// means the last uploaded page is still correct.
    pub fn refresh_captured_page(&mut self) -> Option<&Vram> {
        let landed = std::mem::take(&mut self.upload_pending);
        if matches!(
            self.style,
            IntroStyle::SpinUpParticles | IntroStyle::ScatterParticles | IntroStyle::Swirl
        ) {
            self.captured.as_ref()?;
            self.update_spinup_display();
            return self.captured.as_ref();
        }
        if self.style != IntroStyle::Curtain {
            return if landed { self.captured.as_ref() } else { None };
        }
        self.captured.as_ref()?;
        // A host redraws more often than the style steps: with no frame drawn
        // since the last refresh, neither buffer changes.
        if !landed && !self.display_accum.is_empty() && self.pending_curtain_steps.is_empty() {
            return None;
        }
        self.compose_curtain_intermediate();
        self.update_curtain_display_trail();
        self.captured.as_ref()
    }

    /// Install `page` as though the one-shot capture had already run, so the
    /// curtain's two-pass composition is drivable without a GPU. A test seam -
    /// `pub` (not `cfg(test)`) so `engine-render`'s emitter tests, which live
    /// with the GPU harness in that crate, can reach it across the boundary.
    #[doc(hidden)]
    pub fn seed_capture_for_test(&mut self, page: Vram) {
        self.capture_src = lift_capture_src(&page);
        self.captured = Some(page);
    }

    /// Run the curtain's column pass into the intermediate. Test seam for one
    /// renderer-free half of [`BattleIntro::refresh_captured_page`].
    #[doc(hidden)]
    pub fn compose_intermediate_for_test(&mut self) {
        self.compose_curtain_intermediate();
    }

    /// Run the curtain's display-model step. Test seam for the other
    /// renderer-free half of [`BattleIntro::refresh_captured_page`].
    #[doc(hidden)]
    pub fn update_display_trail_for_test(&mut self) {
        self.update_curtain_display_trail();
    }

    /// One drawn frame of `frame_step` that lands no strip: the wash alone.
    #[doc(hidden)]
    pub fn wash_display_trail_for_test(&mut self, frame_step: u8) {
        self.pending_curtain_steps.push(frame_step);
        self.update_curtain_display_trail();
    }

    /// The CPU display model, for inspection.
    #[doc(hidden)]
    pub fn display_accum_for_test(&self) -> &[u16] {
        &self.display_accum
    }

    /// This frame's row-pass quads, for inspection.
    #[doc(hidden)]
    pub fn pending_row_quads_for_test(&self) -> &[IntroQuad] {
        &self.pending_rows
    }
}

#[cfg(test)]
mod capture_landing_tests {
    use super::*;
    use crate::battle_intro_particles::IntroEnv;

    fn bare_intro(style: IntroStyle) -> BattleIntro {
        let mut env = IntroEnv::new(1);
        let mut trig = IntroEnv::new(1);
        BattleIntro::new(
            style,
            0,
            132,
            IntroQuadTable::neutral(),
            &mut env,
            &mut trig,
            [0, 1, 0x11, 0x12],
        )
    }

    /// The spin-up steps on retail's cadence: one call per three clock
    /// units at step `3`, as the scatter does. Its particle kernel
    /// integrates per call, so a call per unit carries the field further
    /// out and dims it.
    #[test]
    fn the_spinup_steps_every_three_units() {
        let mut a = bare_intro(IntroStyle::SpinUpParticles);
        let mut b = bare_intro(IntroStyle::SpinUpParticles);
        let mut ticked = Vec::new();
        let mut e = 0;
        while e <= 36 {
            ticked = b.tick(e, 3).prims;
            e += 3;
        }
        let _ = a.advance_to(36);
        assert_eq!(a.advance_to(37).prims, ticked, "37 holds 36's frame");
        assert_eq!(a.advance_to(38).prims, ticked, "38 holds 36's frame");
    }

    /// Retail's own frames: the clock starts at `0`, each pass draws at the
    /// clock it finds and leaves its step on it, and a vsync between two
    /// passes keeps the last picture.
    #[test]
    fn a_draw_pass_runs_at_the_clock_it_finds() {
        let mut a = bare_intro(IntroStyle::SpinUpParticles);
        let mut b = bare_intro(IntroStyle::SpinUpParticles);
        let mut at = 0;
        for step in [2, 4, 3, 3] {
            let want = b.tick(at, step).prims;
            assert_eq!(a.draw_pass(step).prims, want);
            assert_eq!(a.held_frame().prims, want);
            at += i16::from(step);
        }
    }

    /// Two source rows, captured 1:1 into a 2-row rect: the top-down path
    /// lands them in order, the `with_flipped_capture` path (WebGL
    /// `readPixels` hands rows bottom-up) reverses them - and nothing else.
    #[test]
    fn a_flipped_capture_reverses_rows_and_only_rows() {
        // Row 0 red, row 1 blue, two pixels wide.
        let mut rgba = Vec::new();
        for c in [[0xF8u8, 0, 0], [0xF8, 0, 0], [0, 0, 0xF8], [0, 0, 0xF8]] {
            rgba.extend_from_slice(&[c[0], c[1], c[2], 0xFF]);
        }
        let red = 0x8000 | 0x1F;
        let blue = 0x8000 | (0x1F << 10);
        let land = crate::vram_capture::FIELD_CAPTURE_LAND;
        let (x, y) = (land.x as usize, land.y as usize);

        let mut plain = bare_intro(IntroStyle::SpinUpParticles);
        plain.land_capture_rgba(&rgba, 2, 2, &Vram::new());
        let page = plain.captured_vram().expect("capture landed");
        // The 2x2 source point-samples across the 320x240 rect; the top half
        // reads row 0, the bottom half row 1.
        assert_eq!(page.pixel(x, y), red, "top-down: first row first");
        assert_eq!(page.pixel(x, y + 239), blue, "top-down: last row last");

        let mut flipped = bare_intro(IntroStyle::SpinUpParticles).with_flipped_capture();
        flipped.land_capture_rgba(&rgba, 2, 2, &Vram::new());
        let page = flipped.captured_vram().expect("capture landed");
        assert_eq!(page.pixel(x, y), blue, "flipped: bottom row first");
        assert_eq!(page.pixel(x, y + 239), red, "flipped: top row last");
    }

    /// The swirl draws on its filmed steps: `3` until the field's frames
    /// leave the pacer's ring, then `2`, then `4` through the late phase.
    #[test]
    fn the_swirl_draws_on_its_own_steps() {
        let mut intro = bare_intro(IntroStyle::Swirl);
        let mut draws = Vec::new();
        for e in 0..=103 {
            let _ = intro.advance_to(e);
            let at = intro.last_frame.as_ref().map(|(at, _)| *at).unwrap();
            if draws.last() != Some(&at) {
                draws.push(at);
            }
        }
        assert_eq!(draws[..4], [0, 3, 6, 9]);
        assert_eq!(draws[17..20], [51, 53, 55]);
        assert_eq!(
            draws[draws.len() - 5..],
            [89, 91, 95, 99, 103][..],
            "{draws:?}"
        );
    }

    /// The scatter draws once every [`SCATTER_FRAME_STEP`] clock units:
    /// the clocks between two draws re-show the last one, and the emitter's
    /// clock lands a step past each draw.
    #[test]
    fn the_scatter_draws_every_third_clock_unit() {
        let mut intro = bare_intro(IntroStyle::ScatterParticles);
        let at = |i: &mut BattleIntro, e: i16| i.advance_to(e).prims.len();
        let three = at(&mut intro, 3);
        assert_eq!(intro.clock, 3 + i16::from(SCATTER_FRAME_STEP));
        assert_eq!(at(&mut intro, 4), three);
        assert_eq!(at(&mut intro, 5), three);
        assert_eq!(intro.clock, 6, "no draw between multiples");
        at(&mut intro, 6);
        assert_eq!(intro.clock, 9);
    }

    /// Every style's capture lands with the mask bit set, the scatter's
    /// included: its moved patches add.
    #[test]
    fn the_scatter_capture_lands_with_the_mask_bit() {
        let mut rgba = Vec::new();
        for c in [[0xF8u8, 0, 0], [0, 0, 0]] {
            rgba.extend_from_slice(&[c[0], c[1], c[2], 0xFF]);
        }
        let land = crate::vram_capture::FIELD_CAPTURE_LAND;
        let (x, y) = (land.x as usize, land.y as usize);
        let mut scatter = bare_intro(IntroStyle::ScatterParticles);
        scatter.land_capture_rgba(&rgba, 2, 1, &Vram::new());
        let page = scatter.captured_vram().expect("capture landed");
        assert_eq!(page.pixel(x, y), 0x801F);
        assert_eq!(page.pixel(x + 319, y), 0x8000);
    }

    /// The page around the frame is retail's: drawn row `d` at
    /// `v = d + 4`, and the rows above and below it, plus the strip past the
    /// right edge, cleared to transparent `0x0000` whatever the scene's VRAM
    /// held there - the layout a live retail shatter state's VRAM shows
    /// (`v 0..=3` and `v >= 228` zero, `v 4..=227` all mask-set).
    #[test]
    fn the_capture_lands_four_rows_down_and_clears_around_it() {
        use crate::vram_capture::{FIELD_CAPTURE_PAGE, FIELD_CAPTURE_V_OFFSET};
        // A white 320x240 frame over a base page full of non-zero junk.
        let rgba = vec![0xFFu8; 320 * 240 * 4];
        let mut base = Vram::new();
        let junk = vec![0x55u8; 1024 * 512 * 2];
        base.write_block(0, 0, 1024, 512, &junk);
        let mut intro = bare_intro(IntroStyle::TileShatter);
        // Outside PSX mode; other tests raise that switch in this process.
        intro.land_capture(&rgba, 320, 240, &base, false);
        let page = intro.captured_vram().expect("capture landed");
        let (px, py) = (FIELD_CAPTURE_PAGE.x as usize, FIELD_CAPTURE_PAGE.y as usize);
        let off = usize::from(FIELD_CAPTURE_V_OFFSET);
        for x in [0usize, 160, 319] {
            for v in 0..off {
                assert_eq!(page.pixel(px + x, py + v), 0, "v {v} above the frame");
            }
            assert_eq!(page.pixel(px + x, py + off), 0xFFFF, "drawn row 0 at v 4");
            assert_eq!(
                page.pixel(px + x, py + off + 239),
                0xFFFF,
                "drawn row 239 at v 243"
            );
            for v in off + 240..256 {
                assert_eq!(page.pixel(px + x, py + v), 0, "v {v} below the frame");
            }
        }
        for y in [256usize, 400, 511] {
            for x in 640..656 {
                assert_eq!(page.pixel(x, y), 0, "the x = 640 strip");
            }
        }
        // Outside the cleared rects the base page survives.
        assert_eq!(page.pixel(656, 300), 0x5555);
    }

    /// The capture is a one-shot and `refresh_captured_page` reports the
    /// landing exactly once for a style with no display model (the curtain
    /// and the two particle styles re-upload theirs every frame) - the page's
    /// re-upload contract.
    #[test]
    fn refresh_reports_the_landing_once_then_goes_quiet() {
        let mut it = bare_intro(IntroStyle::TileShatter);
        assert!(it.needs_capture());
        assert!(it.refresh_captured_page().is_none(), "nothing landed yet");
        let rgba = vec![0xFFu8; 2 * 2 * 4];
        it.land_capture_rgba(&rgba, 2, 2, &Vram::new());
        assert!(!it.needs_capture());
        assert!(
            it.refresh_captured_page().is_some(),
            "landing frame uploads"
        );
        assert!(
            it.refresh_captured_page().is_none(),
            "steady state does not"
        );
        // A second landing is ignored - retail stashes the frame once.
        let black = vec![0u8; 2 * 2 * 4];
        it.land_capture_rgba(&black, 2, 2, &Vram::new());
        assert!(it.refresh_captured_page().is_none(), "re-land is a no-op");
    }

    /// Widescreen: a frame 1.75 times the display's width lands its centred
    /// 320 columns exactly as a 4:3 capture of that column does, and the
    /// shatter's margin pages take the parts beside it.
    #[test]
    fn a_widened_capture_lands_its_column_and_the_margins() {
        use crate::battle_intro_tiles::{MarginSide, margin_land_rect};
        // 560 x 240: red left margin, green column, blue right margin.
        let (w, h) = (560u32, 240u32);
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for _ in 0..h {
            for x in 0..w {
                rgba.extend_from_slice(match x {
                    0..120 => &[0xFF, 0, 0, 0xFF],
                    120..440 => &[0, 0xFF, 0, 0xFF],
                    _ => &[0, 0, 0xFF, 0xFF],
                });
            }
        }
        let column: Vec<u8> = vec![[0u8, 0xFF, 0, 0xFF]; 320 * 240].concat();
        let mut narrow = bare_intro(IntroStyle::TileShatter);
        narrow.land_capture_rgba(&column, 320, 240, &Vram::new());
        let mut wide =
            bare_intro(IntroStyle::TileShatter).with_margin_tiles(DEFAULT_TILE_CORNERS, 7);
        wide.land_capture_rgba_widened(&rgba, w, h, &Vram::new(), 1.75);
        let (a, b) = (
            narrow.captured_vram().unwrap(),
            wide.captured_vram().unwrap(),
        );
        let land = crate::vram_capture::FIELD_CAPTURE_LAND;
        for y in [land.y as usize, land.y as usize + 239] {
            for x in land.x as usize..(land.x + land.w) as usize {
                assert_eq!(a.pixel(x, y), b.pixel(x, y), "column at ({x}, {y})");
            }
        }
        let red = crate::vram_capture::rgb8_to_bgr555(0xFF, 0, 0, true);
        let blue = crate::vram_capture::rgb8_to_bgr555(0, 0, 0xFF, true);
        let left = margin_land_rect(MarginSide::Left, 12);
        let right = margin_land_rect(MarginSide::Right, 12);
        // The margin's inner 120 stage pixels are the frame's; past the
        // frame's edge the outermost column repeats.
        assert_eq!(b.pixel(left.x as usize + 239, left.y as usize), red);
        assert_eq!(b.pixel(left.x as usize, left.y as usize + 100), red);
        assert_eq!(b.pixel(right.x as usize, right.y as usize), blue);
        assert_eq!(
            b.pixel(right.x as usize + 239, right.y as usize + 239),
            blue
        );
        // A widening of 1 is the 4:3 landing exactly.
        let mut one = bare_intro(IntroStyle::TileShatter);
        one.land_capture_rgba_widened(&column, 320, 240, &Vram::new(), 1.0);
        assert_eq!(one.captured_vram().unwrap().as_u16(), a.as_u16());
    }

    /// Widescreen: both particle styles emit exactly retail's primitives at
    /// 4:3 with their margin columns seeded; a widened view adds patches
    /// that sample the two margin pages and keeps every retail one.
    #[test]
    fn the_margin_particles_draw_only_in_a_widened_view() {
        use crate::battle_intro_particles::margin_particle_tpage as margin_tpage;
        use crate::battle_intro_tiles::{MarginSide, margin_page_rect};
        use crate::screen_prim::ScreenPrim;
        // Neither page may lie in the display model's rect, which is written
        // over every frame.
        let trail = crate::battle_intro::CURTAIN_TRAIL_RECT;
        for side in [MarginSide::Left, MarginSide::Right] {
            let r = margin_page_rect(margin_tpage(side), 12);
            assert!(
                r.y + r.h <= trail.y || r.x + r.w <= trail.x || r.x >= trail.x + trail.w,
                "{side:?} page {r:?} under the display model"
            );
        }
        for style in [IntroStyle::ScatterParticles, IntroStyle::SpinUpParticles] {
            let mut retail = bare_intro(style);
            let mut narrow = bare_intro(style).with_margin_particles(7);
            let mut wide = bare_intro(style).with_margin_particles(7);
            wide.set_view_widen(1.75);
            let (mut left, mut right) = (0, 0);
            for e in 0..90 {
                let a = retail.advance_to(e).prims;
                assert_eq!(narrow.advance_to(e).prims, a, "{style:?} clock {e}");
                let b = wide.advance_to(e).prims;
                for p in &b[..] {
                    if let ScreenPrim::Textured(q) = p {
                        let page = (q.tpage & 0x1FF) as i16;
                        left += usize::from(
                            page >= margin_tpage(MarginSide::Left)
                                && page < margin_tpage(MarginSide::Left) + 4,
                        );
                        right += usize::from(
                            page >= margin_tpage(MarginSide::Right)
                                && page < margin_tpage(MarginSide::Right) + 4,
                        );
                    }
                }
                assert!(b.len() >= a.len(), "{style:?} clock {e}");
            }
            assert!(
                left > 0 && right > 0,
                "{style:?}: margins drew {left} / {right}"
            );
        }
    }

    /// Widescreen: the patches that fly past the column pile up there as they
    /// do inside it. The spin-up washes nothing off, so a pixel brighter than
    /// the flat captured picture is one an additive patch left behind.
    #[test]
    fn a_patchs_trail_runs_on_past_the_column() {
        use crate::battle_intro::{CURTAIN_TRAIL_OT, MARGIN_DISPLAY_RECTS};
        use crate::screen_prim::ScreenPrim;
        let (w, h) = (560u32, 240u32);
        let grey = [64u8, 64, 64, 255].repeat((w * h) as usize);
        let level = crate::vram_capture::rgb8_to_bgr555(64, 64, 64, true) & 31;
        let run = |widen: f32| {
            let mut it = bare_intro(IntroStyle::SpinUpParticles).with_margin_particles(7);
            it.set_view_widen(widen);
            it.land_capture_rgba_widened(&grey, w, h, &Vram::new(), 1.75);
            let mut bright = [0usize; 2];
            for e in 0..100 {
                // One picture under any stage column: two at one depth would
                // hide each other by link order.
                let mut under = [0u8; 800];
                for p in it.advance_to(e).prims {
                    if let ScreenPrim::Textured(q) = p
                        && q.ot_index == CURTAIN_TRAIL_OT
                    {
                        let (x0, x1) = (q.xy[0].0 + 240, q.xy[1].0 + 240);
                        under[x0 as usize..x1 as usize]
                            .iter_mut()
                            .for_each(|n| *n += 1);
                    }
                }
                assert!(under.iter().all(|&n| n <= 1), "clock {e}");
                let page = it.refresh_captured_page().expect("the landed page");
                for (n, r) in bright.iter_mut().zip(MARGIN_DISPLAY_RECTS) {
                    *n = (0..usize::from(r.h))
                        .flat_map(|y| (0..usize::from(r.w)).map(move |x| (x, y)))
                        .filter(|&(x, y)| {
                            page.pixel(usize::from(r.x) + x, usize::from(r.y) + y) & 31 > level
                        })
                        .count()
                        .max(*n);
                }
            }
            bright
        };
        let [left, right] = run(1.75);
        assert!(left > 500 && right > 500, "trails {left} / {right}");
        assert_eq!(run(1.0), [0, 0], "nothing beside a 4:3 view");
    }

    /// Widescreen: at 4:3 the shatter emits exactly retail's primitives
    /// (the margin columns are seeded but never drawn); a widened view adds
    /// margin tiles and keeps every retail tile's primitive.
    #[test]
    fn the_margin_tiles_draw_only_in_a_widened_view() {
        let mut retail = bare_intro(IntroStyle::TileShatter);
        let mut wide =
            bare_intro(IntroStyle::TileShatter).with_margin_tiles(DEFAULT_TILE_CORNERS, 7);
        wide.set_view_widen(1.75);
        assert_eq!(wide.view_extra(), 120);
        let mut grew = false;
        for e in 0..40 {
            let a = retail.tick(e, 1).prims;
            let b = wide.tick(e, 1).prims;
            assert!(b.len() >= a.len());
            grew |= b.len() > a.len();
        }
        assert!(grew, "the margins drew");
        let mut again =
            bare_intro(IntroStyle::TileShatter).with_margin_tiles(DEFAULT_TILE_CORNERS, 7);
        again.set_view_widen(1.0);
        let mut base = bare_intro(IntroStyle::TileShatter);
        for e in 0..40 {
            assert_eq!(again.tick(e, 1).prims, base.tick(e, 1).prims);
        }
    }
}

#[cfg(test)]
mod arm_for_battle_tests {
    use super::*;
    use crate::battle_intro_styles::{IntroStyleInputs, select_intro_style};

    /// Disc-free, the arming lands on the selector's style with the
    /// documented fallbacks, and the same seed arms the same emitter.
    #[test]
    fn arming_without_the_overlay_takes_the_selector_style_and_fallbacks() {
        let inputs = IntroStyleInputs::default();
        let a = BattleIntro::arm_for_battle(&inputs, 60, None, None, 0x1234);
        let choice = select_intro_style(&inputs);
        assert_eq!(a.style(), choice.style);
        assert_eq!(a.sub_style(), choice.sub_style);
        let b = BattleIntro::arm_for_battle(&inputs, 60, Some(&[]), Some(&[]), 0x1234);
        assert_eq!(b.style(), a.style());
    }

    /// The emitter's picture is a function of the transition clock, not of
    /// how often a host draws: one host stepping every clock unit and one
    /// drawing on an uneven cadence (several world ticks per redraw, a late
    /// first draw, a redraw with no tick between) emit the same frame at the
    /// same clock. Stepping once per call is what put the native window's
    /// shatter two ticks behind the browser page's.
    #[test]
    fn the_frame_depends_on_the_clock_not_the_draw_cadence() {
        for formation_slot0 in [0u8, 0x10, 0x40, 0xA6] {
            let inputs = IntroStyleInputs {
                formation_slot0,
                ..Default::default()
            };
            let mut every = BattleIntro::arm_for_battle(&inputs, 60, None, None, 0x1234);
            let mut uneven = every.clone();
            let mut at = std::collections::BTreeMap::new();
            for e in 0..40i16 {
                at.insert(e, every.advance_to(e));
            }
            for e in [2i16, 2, 3, 7, 7, 8, 11, 20, 39] {
                assert_eq!(
                    uneven.advance_to(e),
                    at[&e],
                    "style {:?}, clock {e}",
                    uneven.style()
                );
            }
        }
    }
}

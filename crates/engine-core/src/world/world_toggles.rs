//! Engine behaviour toggles: the live gameplay loop, VM-driven dialogue, damage finish, monster targeting, select-attack option, flashing reduction and the entry pulse gate.
//!
//! One subsystem's state, held as a unit on the composite [`World`].
//! Fields keep their retail provenance notes.

/// The rules that differ between the retail builds' programs, keyed by the
/// disc the session runs ([`RegionRules::for_disc`]). The default is the NA
/// executable's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RegionRules {
    /// Which spoils routine pays a won battle.
    pub spoils: legaia_engine_battle_vm::battle_formulas::SpoilsRule,
    /// The battle loader installs a monster's six stats as its record
    /// carries them. The NA loader `FUN_80054CB0` boosts four of them by the
    /// fight's class; the PAL loaders copy each halfword straight into its
    /// actor pair and go on to the spell list (Spanish
    /// `0x80055F74..0x80056038`), and carry no read of the class byte
    /// `ctx[+0x287]` at all.
    pub raw_enemy_stats: bool,
    /// The battle value cluster's words: where the count, total and damage
    /// labels sit on the glyph sheet and how the count makes room for them.
    pub combo_labels: legaia_engine_battle_vm::battle_value_readout::ComboLabelSet,
    /// A text escape `0xC1 n` with `n >= 8` (and not the leader's `0x63`) is
    /// a pen position, not a name: every PAL preprocessor copies the pair
    /// through (Italian `0x80037374..0x800373A0`, French
    /// `0x80036DD0..0x80036DF8`, the same arm in the German and Spanish
    /// programs) and the line renderer sets the pen to the line's left edge
    /// plus `n` (French `0x80037138..0x8003714C`). The NA preprocessor
    /// (`0x8003668C`) and renderer (`FUN_80036888`) have no such arm. The
    /// Italian casino's prize list (`koin1`, PROT 543) tabs its prices with it.
    pub text_pen_escape: bool,
}

impl RegionRules {
    /// The PAL executables' shared rules. The battle words are the Spanish
    /// build's; [`Self::for_disc`] puts each disc's own in.
    pub const PAL: Self = Self {
        spoils: legaia_engine_battle_vm::battle_formulas::SpoilsRule::Pal,
        raw_enemy_stats: true,
        combo_labels: legaia_engine_battle_vm::battle_value_readout::ComboLabelSet::SPANISH,
        text_pen_escape: true,
    };

    /// The rules of the disc a session opened: [`Self::PAL`] on a 50 Hz
    /// build, the NA rules otherwise (and for a source that names no build).
    pub fn for_disc(version: Option<legaia_prot::DiscVersion>) -> Self {
        use legaia_engine_battle_vm::battle_value_readout::ComboLabelSet;
        use legaia_prot::DiscVersion;
        let Some(v) = version.filter(|v| v.is_pal()) else {
            return Self::default();
        };
        Self {
            combo_labels: match v {
                DiscVersion::France => ComboLabelSet::FRENCH,
                DiscVersion::Germany => ComboLabelSet::GERMAN,
                DiscVersion::Italy => ComboLabelSet::ITALIAN,
                DiscVersion::EuropeEnglish => ComboLabelSet::NTSC,
                _ => ComboLabelSet::SPANISH,
            },
            ..Self::PAL
        }
    }

    /// Whether these are a PAL build's rules.
    pub fn is_pal(&self) -> bool {
        self.raw_enemy_stats
    }

    /// The six stats the loader installs for `def` in a fight of this class.
    // PORT: FUN_80054CB0 (PAL sibling: the unboosted record copy)
    pub fn installed_stats(
        &self,
        def: &legaia_engine_battle::monster_catalog::MonsterDef,
        scripted: bool,
    ) -> [u16; 6] {
        if self.raw_enemy_stats && def.raw_stats != [0u16; 6] {
            def.raw_stats
        } else {
            def.installed_stats(scripted)
        }
    }
}

/// Engine behaviour toggles: the live gameplay loop, VM-driven dialogue, damage finish, monster targeting, select-attack option, flashing reduction and the entry pulse gate.
pub struct WorldToggles {
    /// The build-specific rules ([`RegionRules`]): the NA executable's by
    /// default, the PAL ones when the session opened a PAL disc.
    pub region_rules: RegionRules,
    /// Disc text folds `oe` to its ligature ([`legaia_font::fold_oe`]): the
    /// French executable's own rule, set when the session opened that disc.
    pub oe_ligature: bool,
    /// The session runs the PAL console's 50 Hz vsync (`--pal-50hz`, the
    /// *PAL speed* row on a PAL disc; `crate::options::apply_to_world`, which
    /// both hosts re-assert every tick). The per-vsync limits the PAL overlays
    /// rescale read it
    /// ([`legaia_engine_field::escape_timer::EscapeTimerLimits::for_clock`]).
    pub pal_50hz: bool,
    /// Scene-entry VDF pulse **enhancement** gate
    /// ([`crate::world::World::install_entry_vdf_pulse`]). On by default; clearing it
    /// keeps every never-retail-armed morph pack (jou's flesh ground)
    /// static at plain entry, exactly as retail draws it. Retail-armed
    /// scenes are unaffected either way - the installer stands aside for
    /// them regardless.
    pub entry_pulse_enabled: bool,
    /// Photosensitivity guard over the ambient CLUT-cell cyclers (see
    /// [`legaia_engine_menus::options::OptionsState::reduce_flashing`]). When `true`
    /// (the default - a host that never plumbs options stays safe),
    /// [`crate::world::World::step_ambient_fx`] writes each cell at its running mean
    /// brightness (`clut_cell_fx::SoftenedCell`) instead of jumping, so
    /// full-swing per-tick strobes (koin3's dance floor) show half lit and
    /// steady. Hue / saturation sweeps pass
    /// through untouched. The move-VM state itself always advances
    /// retail-exact - this only shapes the VRAM presentation.
    pub(crate) reduce_flashing: bool,
    /// The dither word `_DAT_8007BA66`, which `FUN_80016B6C` copies into the
    /// DRAWENV `dtd` bit each frame. Boots on (`FUN_8001D424`, `0x8001D520`);
    /// op `4C ED` writes it, and the ending scenes clear it across each
    /// vignette's closing wipe. Only a PSX-mode frame shows it.
    pub draw_dither: bool,
    /// Retail's **visible-tile crop** on the field ground + decoration layers
    /// (`legaia_engine_world_views::field_view_window::field_view_cells`), from
    /// [`legaia_engine_menus::options::OptionsState::retail_view_window`]. Default on; it
    /// only takes effect at retail framing.
    pub view_window_crop: bool,
    /// The volumetric ground-fog **enhancement**
    /// ([`legaia_render_kernels::fog_volume`], stepped by `World::tick`), from
    /// [`legaia_engine_menus::options::OptionsState::volumetric_fog`]. Default **off** here
    /// so headless hosts (replays, oracles) carry no enhancement; the play
    /// hosts push their option (default on) through
    /// [`crate::options::apply_to_world`]. Off resets the bank,
    /// so every host draws exactly what it drew without the feature.
    pub volumetric_fog: bool,
    // --- live gameplay loop (Field <-> Battle round trip) -----------------
    /// Master opt-in for the **field side** of the in-`tick` Field <-> Battle
    /// round trip: the step-driven random-encounter roll.
    ///
    /// When `false` the Field branch of [`crate::world::World::tick`] runs the field VM +
    /// locomotion but never rolls an encounter, and neither does the overworld's region
    /// reader. When `true` it also drives
    /// [`crate::world::World::live_field_tick`] - per-step roll, transition countdown, and
    /// the automatic `Field -> Battle` flip resolving a real formation.
    ///
    /// The **battle side is not gated by this flag.** Once the world is in
    /// [`legaia_engine_mode::mode::SceneMode::Battle`] - however it got there: this roll, a field
    /// carrier's scripted `3E FF` fight, a world-map entity's contact, or a
    /// direct [`crate::world::World::enter_battle`] - [`crate::world::World::tick`] always drives
    /// [`crate::world::World::live_battle_tick`], because a battle that cannot resolve is a
    /// soft-lock. Retail has no "loop enabled" concept either
    /// (`FUN_801E295C`). Hosts that want a driven-battle-only slice can
    /// simply leave this flag off and enter battle themselves.
    ///
    // REF: FUN_801E295C (the retail action SM, which has no such gate)
    pub live_gameplay_loop: bool,
    /// Opt-in, NON-FAITHFUL gameplay tweak: when a monster picks a single
    /// living party member to attack, override the (faithful, random) choice
    /// with the lowest-HP living member. Off by default - the retail behaviour
    /// is a uniform random target. The faithful random target is still rolled
    /// in full (identical RNG-call count + stream); only the final single
    /// party slot is replaced, so a replay stays internally deterministic and
    /// all downstream battle RNG is unaffected. All-party / monster-band / self
    /// targets are never touched.
    ///
    /// This and the seven tuning values ([`Self::exp_rate_permille`],
    /// [`Self::gold_rate_permille`], [`Self::enemy_stat_permille`],
    /// [`Self::enemy_attack_permille`], [`Self::spirit_ap`],
    /// [`Self::damage_ap`], [`Self::seru_catch_pct`]) are *starting* values: a
    /// New Game copies them into its rules, and a run in play reads its own
    /// (`World::run_values`). They apply directly only outside a run.
    pub smarter_monster_targeting: bool,
    /// Opt-in: route field NPC dialogue through the inline-script field-VM
    /// runner ([`crate::world::World::drive_inline_dialogue`]) instead of the simplified
    /// `current_dialog` / `OwnedDialogPanel` path, so dialogue branch handlers
    /// actually execute (story-flag tests, `SET`/`CLEAR`, scene changes). Off
    /// by default - when off, behaviour is identical to before.
    pub use_vm_dialogue: bool,
    /// Route the live basic-attack damage through the retail damage
    /// finisher ([`legaia_engine_battle_vm::battle_formulas::damage_finish`], the port
    /// of `FUN_801ddb30`) instead of stopping at the raw roll. The finisher
    /// adds the universal post-stages - the party defender's equipment
    /// elemental-resistance ladder (live, off the character's ability words
    /// via [`crate::world::World::defender_resist`]), the rand-based no-damage floor on a
    /// hit mitigation zeroed, and the 9999 cap. The guard halve is
    /// deliberately not taken here: the melee kernel already charges the
    /// Spirit stance as its guard-roll triple. **On by default** - retail
    /// always runs the finisher after the melee roll; `false` keeps the flat
    /// pre-finisher path (min-floor 1, `0xFFFF` cap) for comparison. The
    /// finisher draws one RNG **only** when the hit zeroes out, matching
    /// retail.
    pub use_damage_finish: bool,
    /// Battle "Select Attack" option - retail config word `0x800846C4`,
    /// the pause menu's row ([`legaia_engine_system::option_values::SelectAttackOpt`]): whether
    /// the ring's Attack arm shows the `Auto | Command` prompt (`0x78`), goes
    /// straight to the target cursor (`0x5A`) or straight to the directional
    /// arts entry (`0x50`) - `FUN_801D0748`'s `0x28` Left arm at
    /// `0x801D15E0..0x801D1650`. Hosts mirror their `OptionsState` onto this
    /// the way they mirror [`crate::world::FieldLocomotion::run_default`].
    pub select_attack: legaia_engine_system::option_values::SelectAttackOpt,
    /// The options screen's **Battle Command** row (config word
    /// `0x800846C8`): directional buttons, or the cross button over a
    /// highlighted arm. Only the second highlights a command chip - the menu
    /// SM's pre-dispatch block (`FUN_801D0748`, `0x801D07FC..0x801D0AC0`)
    /// runs under `_DAT_800846C8 != 0` and stamps the highlighted arm's
    /// frame style. Read by `legaia_engine_battle_hud::battle_chip_highlight`.
    pub battle_command: legaia_engine_system::option_values::BattleCommandOpt,
    /// The options screen's **Battle Camera** row (config word
    /// `0x800846C0`, Close / Normal / Far), which the battle camera's action
    /// shots read (`BattleCamera::set_camera_option`). Hosts mirror their
    /// `OptionsState` onto this through `crate::options::apply_to_world`.
    pub battle_camera: legaia_engine_system::option_values::BattleCameraOpt,
    /// The options screen's **Field HP Display** row (config word
    /// `0x800845C4`, Immediate / Gradual / Display Off). The field party
    /// HUD (`FUN_801D0D38`) reads it as its idle delay - `0x28` frames,
    /// `0xA0` frames, or never - so hosts mirror their `OptionsState` onto
    /// this through `crate::options::apply_to_world` and both ask
    /// `world_map_panel_host::field_hud_view_mode`.
    pub field_hp_display: legaia_engine_system::option_values::HpDisplayOpt,
    /// Draw the overworld's per-placement **entity markers**
    /// (`legaia_engine_world_views::world_map_markers`: a cyan post at each portal, green at
    /// each NPC, red at each encounter zone). A port debug overlay, not a
    /// retail draw - a retail frame at a town entrance shows the town's own
    /// mesh and nothing over it - so it is off by default; the native window
    /// raises it under `LEGAIA_WORLD_MAP_MARKERS=1`. The player's stand-in
    /// marker (drawn only when the leader's mesh is missing) is not gated.
    pub overworld_marker_overlay: bool,
    /// The battle frame driver's discarded `rand()` draw
    /// ([`crate::world::World::tick_battle_pass_draw`]): one draw from the
    /// shared stream on every battle pass, whose result retail never reads.
    /// On by default - it is retail behaviour, and every outcome roll's
    /// position in the stream depends on it. Clearing it is a tooling knob
    /// (an A/B over the stream), not an enhancement.
    pub battle_pass_rand_draw: bool,
    /// Run the battle action SM `FUN_801E295C` once a battle frame, retail's
    /// cadence ([`crate::world::World::battle_sm_pass_due`]), instead of once
    /// a vsync. The faithful model and the default
    /// ([`DEFAULT_BATTLE_SM_FRAME_CADENCE`]); clearing it runs the per-vsync
    /// SM (see `docs/subsystems/battle-stage-camera/frame-step.md`, the frame step).
    /// The engine never reads the process environment for it: the native
    /// session sets it from `LEGAIA_BATTLE_FRAME_CADENCE` (`0` lowers it)
    /// (`legaia_engine_session::native::apply_env_world_toggles`, which a
    /// corpus run's child processes inherit) and the browser play page from
    /// its `set_battle_frame_cadence` switch.
    pub battle_sm_frame_cadence: bool,
    /// Run an ordinary battle frame on the step retail's frame cost gives this
    /// party's size (`World::ordinary_battle_frame_step`), not the two-vsync
    /// default. On in a bare `World` and on both play hosts; the native
    /// session lowers it under `LEGAIA_BATTLE_PARTY_STEP=0`
    /// (`legaia_engine_session::native::apply_env_world_toggles`), and the
    /// play page has no setter for it.
    pub battle_party_cost_step: bool,
    /// Opt-in frame-step source, off by default (the step tables stay the
    /// default clock): a battle pass's frame cost is the larger of its
    /// CPU term (the PCSX-Redux tables behind [`Self::battle_party_cost_step`]
    /// and the cast arm tables) and the modelled GPU wait over the table the
    /// host drew last (`BattleState::drawn_table_cost`,
    /// `legaia_engine_system::gpu_draw_cost`), retail's
    /// `max(cpu, dma + draw)` entry. The native session raises it from
    /// `LEGAIA_BATTLE_GPU_COST=1`; only the native window prices its frames.
    pub battle_gpu_cost_step: bool,
    /// Whose GPU timing rules price the drawn table the GPU-cost steps read
    /// ([`Self::battle_gpu_cost_step`], [`Self::field_gpu_cost_step`]): the
    /// DuckStation costs by default, or mednafen's own rules
    /// (`legaia_engine_system::gpu_draw_cost::mednafen`), a Mednafen- /
    /// hardware-scale experiment. Neither touches a frame while both steps
    /// are down. The native session takes `LEGAIA_GPU_COST_TIMING=mednafen`.
    pub gpu_cost_timing: legaia_engine_system::gpu_draw_cost::GpuTiming,
    /// Price a battle pass's effect walk and move-VM parts off the frame its
    /// census counted. The census is taken behind a pass, so the price a pass
    /// pushes holds the last drawn frame's primitives, poses and parts; the
    /// walker's branches were read at the push, a pass ahead of the rest, and
    /// a spark burst caught up in the tail counted its sweeps twice. Held
    /// against the retail runner on the recordings' steps, the walker lands
    /// on its own frame with this on. Native sessions take
    /// `LEGAIA_BATTLE_WALKER_CENSUS_FRAME` (`0` / `1`).
    pub battle_walker_census_frame: bool,
    /// Seat a hit's spark burst (effect ids `4` / `0x13`) where retail's anim
    /// tick does, trigger and burst ahead of the frame's effect-pool walker
    /// (`FUN_801DFDF0` under `FUN_80047430`, the walker `FUN_801E0080` from
    /// the draw tick behind it), so one walk sweeps the new master with the
    /// rest. On by default. Off, the burst is seated in the frame's tail and
    /// its master caught up there: the walker's draws for the older masters
    /// come ahead of the burst's, so an art's lightning stands elsewhere. The
    /// fitted pricing counts the burst's walk alike either way, so the toggle
    /// moves no frame step and the stream runs on alike. Native sessions take
    /// `LEGAIA_BATTLE_BURST_SPAWN_ORDER` (`0` / `1`).
    pub battle_burst_spawn_order: bool,
    /// On by default: on a console's or Mednafen's battle timing
    /// ([`Self::battle_cd_timing`] not PCSX-Redux), a census-priced frame's
    /// work runs on the R3000's own clock, each routine at its console cycles
    /// (`legaia_engine_battle_loop::console_cost`), and Mednafen's CD polls
    /// take Mednafen's share of it, its GPU's wait beside them
    /// ([`Self::battle_mednafen_gpu_wait`]). Off, those timings read the price
    /// PCSX-Redux's two cycles an instruction make. PCSX-Redux's timing never
    /// reads it. `LEGAIA_BATTLE_CONSOLE_FRAME_COST=0` on a native session.
    pub battle_console_frame_cost: bool,
    /// Opt-in: on the console clock ([`Self::battle_console_frame_cost`]), a
    /// census-priced frame takes the grounded table's console twin
    /// (`console_cost::frame_hblanks`) as its whole price, where the default
    /// keeps the pricing in force's level and takes the twin's ratio of the
    /// two clocks (`console_cost::rescale`). The fitted price's error on a
    /// fight is a PCSX-Redux fit's, and the rescale carries it onto the
    /// console: on the Rage string the fitted price sits `6` to `22` hblanks
    /// over the twin, which reads Mednafen's own CPU word to about two.
    /// Untouched by [`Self::battle_grounded_frame_cost`], which prices
    /// PCSX-Redux's timing as well. `LEGAIA_BATTLE_CONSOLE_TWIN=1` on a
    /// native session.
    pub battle_console_twin_cost: bool,
    /// On by default: on the console clock ([`Self::battle_console_frame_cost`]),
    /// the summon's opening states `0x33` / `0x34` are priced on the census
    /// like an ordinary frame, in place of the band's measured full-party row
    /// (`460` / `462` on every pass). Against the four Mednafen summon
    /// recordings it lifts the step agreement through `0x33..0x35` on Nighto,
    /// Swordie and Theeder and leaves Orb's, and the default ladder seed keeps
    /// every milestone. The console table prices that census directly
    /// (`frame_clock`, the arm [`Self::battle_console_twin_cost`] opens).
    /// On PCSX-Redux's timing the census read those states a
    /// step over retail's ring, so that timing keeps the row either way.
    /// `LEGAIA_BATTLE_SUMMON_OPENING_CENSUS=0` lowers it on a native session.
    pub battle_summon_opening_census: bool,
    /// The GPU's wait over the battle bodies priced on the packets retail's
    /// leaves link, at their GTE corners (the census's linked set,
    /// `SceneHost::battle_body_packets`), in place of the host's drawn body
    /// meshes: the leaves cull a negative `NCLIP` only, so a body's faces
    /// whose corners land on one pixel or one line are linked and drawn,
    /// which the host's meshes leave out. On by default; read only where
    /// the frame waits out the GPU ([`Self::battle_mednafen_gpu_wait`],
    /// [`Self::battle_gpu_cost_step`]), so the play hosts' timing never
    /// reads it. `LEGAIA_BATTLE_GPU_CENSUS_BODIES=0` on a native session
    /// prices the host's drawn body meshes instead.
    pub battle_gpu_census_bodies: bool,
    /// On by default: on a console's or Mednafen's field timing
    /// ([`Self::field_cd_timing`] not PCSX-Redux), a field, cutscene or
    /// overworld frame's work runs on the R3000's own clock
    /// (`world::field_console`), and the frame waits out the table the GPU
    /// drew for the frame before it, priced on Mednafen's rules off the
    /// primitives the model already walks. Off, those timings read the price
    /// PCSX-Redux's clock makes. PCSX-Redux's timing never reads it.
    /// `LEGAIA_FIELD_CONSOLE_FRAME_COST=0` on a native session.
    pub field_console_frame_cost: bool,
    /// Opt-in, off by default: a field or cutscene frame's cost is the larger
    /// of the field model's price ([`Self::field_frame_cost`]) and the
    /// modelled GPU wait over the table the host drew last
    /// (`World::note_drawn_table_cost`), retail's `max(cpu, dma + draw of
    /// the previous pass's table)` entry (`FUN_800173BC`'s `DrawSync(0)` at
    /// `0x800174D8`). The field model is on PCSX-Redux's scale, whose GPU is
    /// free; this is for a Mednafen- / hardware-scale run. The native session
    /// raises it from `LEGAIA_FIELD_GPU_COST=1`; only the native window
    /// prices its frames.
    pub field_gpu_cost_step: bool,
    /// On by default: a party art commit's `"ME"` keyframe decode priced
    /// into its battle frame (`frame_clock::me_decode_work`; `FUN_8002B28C`
    /// from `FUN_8004AD80`), the retail work of the commit pass. It carries
    /// the Super Arts' voiced commit passes over the step-`4` edge as
    /// retail's are (`battle-stage-camera/frame-cost-gpu.md`, an art's keyframe
    /// decode).
    /// It also prices the results sequencer's two heavy passes, the
    /// voice banks' install and the results frame's (`frame_clock::VICTORY_BANK_PASS_WORK`),
    /// so the win pose's commit pass crosses the step-`4` edge as retail's.
    /// The native session sets it either way from `LEGAIA_BATTLE_ME_DECODE`.
    pub battle_me_decode_cost: bool,
    /// Opt-in, off by default: an arts shout's CD read priced from its own
    /// `--cd-trace` recordings, the polls running from the read the seek opens
    /// to `14` vsyncs past the span (`frame_clock::ARTS_SHOUT_READ_TAIL_VSYNCS`)
    /// at `frame_clock::ARTS_SHOUT_POLL_WORK_RATIO_MILLI` and stopping where the
    /// read ends (`frame_clock::xa_poll_tail_cost`). Retail's numbers, but over
    /// the arts films it lifts the image and costs the Super Arts' camera. The
    /// native session sets it either way from `LEGAIA_BATTLE_ARTS_SHOUT_CD`.
    pub battle_arts_shout_cd: bool,
    /// What a frame a capture-band module's own line (or the cue funnel's
    /// clip) loads costs over the census's work of the pass, in thousandths
    /// (`frame_clock::module_line_polled_cost`). The default is
    /// `frame_clock::XA_POLL_WORK_RATIO_MILLI`, the share the capture-band
    /// lines read on retail's own work. The native session takes another
    /// from `LEGAIA_BATTLE_MODULE_LINE_RATIO` (thousandths).
    pub battle_module_line_ratio_milli: u32,
    /// A frame a capture-band module's line or the cue funnel's clip polls
    /// costs `frame_clock::ARTS_SHOUT_CENSUS_RATIO_MILLI` times the census's
    /// priced work of the pass, the share an arts shout's frames take, in
    /// place of `battle_module_line_ratio_milli` over the one-price line.
    /// The native session sets it either way from `LEGAIA_BATTLE_POLLED_LEAF`.
    pub battle_polled_leaf_cost: bool,
    /// Opt-in census term, off by default: the effect pool's share of a
    /// census-priced battle frame is the retail walker's branches since the
    /// last priced pass, each at its cycle count
    /// (`frame_clock::effect_walk_cost`, counted in `retail-exec`), in place
    /// of the flat `EFFECT_POOL_CHILD_COST_MILLI` a live child. Measured over
    /// the four film sets it moves the image means by `.001` or less either
    /// way, so the default keeps the flat price. The native session raises
    /// it from `LEGAIA_BATTLE_WALK_COST=1`.
    pub battle_effect_walk_cost: bool,
    /// On by default: a field frame's cost priced from the derived per-unit
    /// table, retail's own instruction counts on PCSX-Redux's clock
    /// ([`field_frame_units::derived_field_frame_cost`](super::field_frame_units::derived_field_frame_cost)),
    /// with the interrupt term, in place of the fitted weights
    /// ([`field_frame_cost::field_frame_cost`](super::field_frame_cost::field_frame_cost)),
    /// which it matches or beats on every field frame-cost gate. Off runs the
    /// fitted model. A timing model, not a fidelity knob, so
    /// [`Self::pin_retail`] leaves it alone; the native session takes
    /// `LEGAIA_DERIVED_FRAME_COST=0` / `=1` either way.
    pub derived_frame_cost: bool,
    /// Opt-in, off by default: a battle frame's cost priced from the derived
    /// table in place of the fitted census lines. The census's units
    /// (`legaia_engine_battle_loop::derived_cost::DerivedUnits`) are priced
    /// with the table, the move-VM part ticks, the walker's branches and the
    /// `"ME"` decodes beside them, with the vblank interrupts the work spans
    /// (`docs/subsystems/battle-stage-camera/frame-cost-census.md`, "The derived table"). A
    /// timing model, so [`Self::pin_retail`] leaves it alone; the native
    /// session raises it from `LEGAIA_BATTLE_DERIVED_FRAME_COST=1`.
    pub battle_derived_frame_cost: bool,
    /// Opt-in, off by default: a battle frame's cost priced from the
    /// grounded table (`legaia_engine_battle_loop::grounded_cost`), every
    /// term a cycle count of retail's own routine on the path the frame
    /// takes through it: each primitive's leaf pass and off-screen exit, each
    /// draw's objects, angles, clip morph and decode path, the fixed
    /// routines by the actors they walk, the HUD's packets, and the
    /// interrupts as a step at each vertical blank
    /// (`docs/subsystems/battle-stage-camera/frame-cost-grounded.md`, "The grounded table").
    /// Takes the census on the leaves' own rules, and stands ahead of
    /// [`Self::battle_derived_frame_cost`] when both are raised. A timing
    /// model, so [`Self::pin_retail`] leaves it alone; the native session
    /// raises it from `LEGAIA_BATTLE_GROUNDED_FRAME_COST=1`.
    pub battle_grounded_frame_cost: bool,
    /// On by default, read by the grounded table alone: a turn pick's
    /// side-band slot read is priced sector by sector in the frames its
    /// sectors land in, and on the pass that issues it
    /// (`grounded_cost::SideBandSlot`), in place of one mean over the
    /// stage. PCSX-Redux's drive only; a drive that seeks keeps the mean.
    /// The native session lowers it from
    /// `LEGAIA_BATTLE_SIDEBAND_SECTOR_COST=0`.
    pub battle_sideband_sector_cost: bool,
    /// On by default, read by the grounded table alone: each vertical blank
    /// a battle frame's time spans is charged the score calc of that blank,
    /// the notes it keys and the events it decodes
    /// (`World::note_score_blank_cycles`, `grounded_cost::with_scored_interrupts`),
    /// in place of the handler's mean. PCSX-Redux's timing only. The native
    /// session lowers it from `LEGAIA_BATTLE_SCORE_BLANK_COST=0`.
    pub battle_score_blank_cost: bool,
    /// On by default, read by the grounded table alone: the score calc of
    /// the blank a battle frame opens on holds the frame's start, which
    /// brings its own blanks forward (`grounded_cost::with_scored_interrupts`).
    /// The native session lowers it from
    /// `LEGAIA_BATTLE_SCORE_OPENING_BLANK=0`.
    pub battle_score_opening_blank: bool,
    /// On by default, read by the grounded table alone: the pass on which
    /// the battle seek-ahead selector sends its seek pays the three
    /// commands' waits (`grounded_cost::SELECTOR_SEEK_CYCLES`). PCSX-Redux's
    /// timing only. The native session lowers it from
    /// `LEGAIA_BATTLE_SELECTOR_SEEK_COST=0`.
    pub battle_selector_seek_cost: bool,
    /// On by default, read by the grounded table and the cast bands it prices:
    /// a frame that opens on a changed audio level pays for its apply
    /// (`grounded_cost::LEVEL_CHANGE_CYCLES`). PCSX-Redux's timing only. The
    /// native session lowers it from `LEGAIA_BATTLE_LEVEL_CHANGE_COST=0`.
    pub battle_level_change_cost: bool,
    /// On by default: a summon's drive on PCSX-Redux's timing answers a seek
    /// after that machine's own count of cycles, and a module's seek sent
    /// while the selector's runs holds its pass for the rest of it
    /// (`battle_cd_drive::PcsxSeek`). The native session lowers it from
    /// `LEGAIA_BATTLE_PCSX_CAST_DRIVE=0`.
    pub battle_pcsx_cast_drive: bool,
    /// On by default: the battle census decides each primitive by the
    /// dispatcher leaves' own rules on the GTE's integer corners (the winding
    /// test with its zero kept, the near floor on `OTZ`, the off-screen test
    /// where the leaf runs it, bodies included) in place of the float rules,
    /// and a census-priced frame is priced on those counts unit by unit
    /// (`frame_clock::leaf_frame_work`) instead of the one-price line fitted
    /// on the float rules' counts. Always on under
    /// [`Self::battle_derived_frame_cost`]; the native session sets it either
    /// way from `LEGAIA_CENSUS_RETAIL_CULLS`.
    pub battle_census_retail_culls: bool,
    /// Under [`Self::battle_census_retail_culls`], a sinking body's
    /// floor-clipped walk priced whole on the retail interpreter's units and
    /// its corners' fates against the floor
    /// (`derived_cost::floor_walk_cycles`), where the leaves drop the body's
    /// objects and primitives. Off, the walk is the line's excess
    /// (`frame_clock::floor_clip_walk_work`), which read the arts films'
    /// sinks `4` to `37` hblanks under retail. On by default; the session
    /// lowers it from `LEGAIA_BATTLE_FLOOR_WALK=0`.
    pub battle_floor_walk_whole: bool,
    /// A body, ghost or effect part breaking up (`+0x7A` up) priced through
    /// the shatter renderer `FUN_80029888` / `FUN_80029DD8`, where it counted
    /// as a dispatcher draw (`derived_cost::shatter_walk_cycles`): about `160`
    /// hblanks a frame on Gimard's body. On by default; the session lowers it
    /// from `LEGAIA_BATTLE_LEAF_SHATTER=0`.
    pub battle_leaf_shatter: bool,
    /// Under [`Self::battle_census_retail_culls`], the seats a short party
    /// leaves empty taken off the leaves' full-party intercept
    /// (`frame_clock::leaf_party_shortfall`). On by default; the session
    /// lowers it from `LEGAIA_BATTLE_LEAF_PARTY=0`.
    pub battle_leaf_party: bool,
    /// Under [`Self::battle_census_retail_culls`], the leaves' backdrop
    /// share (`frame_clock::LEAF_BACKDROP_WORK`) charged only while the
    /// ground grid draws: the share is the grid's walk of every cell
    /// (`FUN_801D02C0`'s pass 1, `derived_cost::GRID_FIXED_CYCLES`), which
    /// `FUN_8001D058` skips with the rest of the routine while bit 3 of
    /// `0x1F800394` is clear, and the backdrop pair's primitives are priced
    /// by their fates. Off, a frame that draws the pair without the grid (a
    /// Super Art's slow-motion return) keeps the share, which read those
    /// frames about `50` hblanks over retail's. On by default; the session
    /// lowers it from `LEGAIA_BATTLE_LEAF_GRID_WALK=0`.
    pub battle_leaf_grid_walk: bool,
    /// A leaf-priced battle frame's weapon trails cost the sweep driver's
    /// capture walk and band calls at their own cycles, in place of the
    /// fitted price a packet (`frame_clock::leaf_trail_sweep_work`). On by
    /// default; a native session lowers it from
    /// `LEGAIA_BATTLE_LEAF_TRAIL_SWEEP=0`.
    pub battle_leaf_trail_sweep: bool,
    /// An arts shout's polls end where retail's stop watch pauses the drive:
    /// the window runs from the read the seek opens to the `Pause`, the
    /// clip's span at the head's pace plus the read's tail
    /// (`frame_clock::arts_shout_window_hblanks`), and the pass the `Pause`
    /// lands in runs the rest of its work at full speed
    /// (`frame_clock::xa_poll_tail_cost_hblanks`), the census ratio
    /// unchanged. Off, the window is the cue's span plus the drive word's
    /// tail (`frame_clock::XA_READ_TAIL_VSYNCS`), two to six vsyncs past
    /// retail's. On by default; the session lowers it from
    /// `LEGAIA_BATTLE_ARTS_SHOUT_WINDOW=0`.
    pub battle_arts_shout_window: bool,
    /// What a frame an arts shout's polls load costs over the census's
    /// priced work of the pass, in thousandths
    /// (`frame_clock::ARTS_SHOUT_CENSUS_RATIO_MILLI` by default). The native
    /// session takes another from `LEGAIA_BATTLE_ARTS_SHOUT_RATIO`
    /// (thousandths).
    pub battle_arts_shout_ratio_milli: u32,
    /// Under [`Self::battle_census_retail_culls`], the effect pool priced by
    /// the walker's branches at the retail walker's own cycles
    /// (`frame_clock::leaf_walker_work`), retired children's overrun
    /// advances among them, in place of the flat price a live child scaled
    /// with the move-VM parts. On by default; the session lowers it from
    /// `LEGAIA_BATTLE_LEAF_WALKER=0`.
    pub battle_leaf_walker: bool,
    /// Under [`Self::battle_census_retail_culls`], what a frame's
    /// handler-bank-2 bodies save on bank 2's shorter leaves, past the share
    /// the fitted prices hold (`frame_clock::leaf_bank2_work`). Opt-in: the
    /// session raises it from `LEGAIA_BATTLE_LEAF_BANK2=1`.
    pub battle_leaf_bank2: bool,
    /// A summon band's arms priced by their own frames on PCSX-Redux's timing:
    /// the census's work, under the stop watch's polls while the module's line
    /// plays (`World::summon_band_priced`), in place of the per-arm steps read
    /// off one recording in one fight. Only for the modules that work explains
    /// (`cast_module_frame_step::OWN_COST_SUMMONS`). On a console's clock the
    /// same holds of a capture cast's band (`World::capture_band_priced`,
    /// `OWN_COST_CAPTURES`). On by default; the session lowers it from
    /// `LEGAIA_BATTLE_SUMMON_OWN_COST=0`.
    pub battle_summon_own_cost: bool,
    /// A cast arm that runs at a recorded step costs at least the work the
    /// census counts on the frame being priced. The recorded steps are one
    /// fight's, most of them a lone caster's, so a full party's bodies are in
    /// none of them: retail's summon opening runs its seek and page-in arms at
    /// step `2` with three seats up and at step `1` with one. On by default;
    /// the session lowers it from `LEGAIA_BATTLE_ARM_STEP_FLOOR=0`.
    pub battle_arm_step_floor: bool,
    /// On PCSX-Redux's timing, a voice clip the cue funnel starts (an item's,
    /// a Spirit's, a Heal's, a melee sting's) loads the frame from one seek
    /// behind its cue to its last sector, as an arts shout does
    /// (`World::time_funnel_clip`). Off, the pass behind the cue takes a flat
    /// [`XA_STREAM_ONSET_COST`](legaia_engine_battle_loop::frame_clock::XA_STREAM_ONSET_COST)
    /// and the load runs a fixed tail past the span.
    /// `LEGAIA_BATTLE_FUNNEL_CLIP_SEEK=0` lowers it. A console's timing reads
    /// none of it.
    pub battle_funnel_clip_seek: bool,
    /// On PCSX-Redux's timing, a frame under any battle clip's polls costs its
    /// own work on the grounded table over the share the polls leave
    /// (`World::clip_frames_on_grounded_table`), as a cast module's band does
    /// under its line. Off, a funnel clip's or a shout's polled frame is a
    /// fitted multiple of the census's work. The frames no clip loads keep
    /// the fight's own pricing. `LEGAIA_BATTLE_CLIP_FRAME_COST=0` lowers it.
    pub battle_clip_frame_cost: bool,
    /// An enemy cast's band runs on its own frames' cost under the polls of
    /// the module's line, in place of the steps read off one recording
    /// (`World::band_on_own_frames`). `LEGAIA_BATTLE_CAPTURE_BAND_COST=0`
    /// lowers it.
    pub battle_capture_band_cost: bool,
    /// [`Self::battle_capture_band_cost`] for a summon's band.
    /// `LEGAIA_BATTLE_SUMMON_BAND_COST=0` lowers it.
    pub battle_summon_band_cost: bool,
    /// The same on a console's clock, where the summon arms otherwise keep
    /// their recorded steps. No console has been recorded, so nothing says
    /// whether the poll share these frames are priced at is a console's. Off;
    /// `LEGAIA_BATTLE_SUMMON_BAND_CONSOLE=1` raises it.
    pub battle_summon_band_console: bool,
    /// [`Self::battle_leaf_bank2`] for every leaf of the dispatcher: each
    /// primitive at its own leaf and path, past what the fitted prices hold
    /// (`frame_clock::leaf_path_work`), in place of the bank-2 term alone.
    /// Opt-in, since films at a step's edge fall with it
    /// (`docs/subsystems/battle-stage-camera/frame-cost-leaves.md`, "A body
    /// on bank 2"): the session raises it from `LEGAIA_BATTLE_LEAF_PATHS=1`.
    pub battle_leaf_paths: bool,
    /// Under [`Self::battle_census_retail_culls`], the HUD a frame shows
    /// priced through the battle template tick's packets
    /// (`frame_clock::hud_template_work`): the roster panels, the readout
    /// bar, the plaques, the move name and the message bar, each its plate
    /// and its glyphs, over the HUD level the leaves' intercept holds. Off by
    /// default: on the film sets it lifts the arts and enemy casts but one
    /// strike film falls past `.01` and the strikes' mean does not rise. The
    /// session raises it from `LEGAIA_BATTLE_LEAF_HUD=1`.
    pub battle_leaf_hud: bool,
    /// Under [`Self::battle_census_retail_culls`], each live move-VM part
    /// priced for the actor render's list walk over the leaves' fitted tick
    /// weight (`frame_clock::leaf_part_walk_work`). Off by default, with
    /// [`Self::battle_leaf_hud`], whose arts films it was fitted beside; the
    /// session raises it from `LEGAIA_BATTLE_LEAF_PART_WALK=1`.
    pub battle_leaf_part_walk: bool,
    /// Under [`Self::battle_census_retail_culls`], each effect node's kind-4
    /// ring build priced at the builder's own cycles
    /// (`frame_clock::leaf_build_work`). On by default: with the trail's
    /// sweep it lands Frost Breath's return on retail's step and lifts the
    /// arts' and enemy casts' step agreement, no film falling past `.01`.
    /// The session sets it either way from `LEGAIA_BATTLE_LEAF_BUILDS`.
    pub battle_leaf_builds: bool,
    /// On PCSX-Redux's battle timing, price a run action's passes and a
    /// granted flee's exit on the grounded table whatever prices the fight
    /// (`grounded_cost::EndFrame::Escape`). On the recorded flee the line
    /// reads the run `10` to `30` hblanks over and carries its last passes
    /// past `0x1FF`; the table reads it within `5` until the last four. Behind the end signal retail runs
    /// neither the action machine, the separation driver nor the effect
    /// walker, which the fitted line's intercept holds: it priced every pass
    /// of the exit about `50` hblanks over, on step `3` where retail runs
    /// `2`. `LEGAIA_BATTLE_ESCAPE_EXIT_TABLE=0` / `=1` in a native session.
    pub battle_escape_exit_table: bool,
    /// Under [`Self::battle_census_retail_culls`], the census priced on the
    /// retail interpreter's own frames (`frame_clock::regrounded_leaf_frame_work`):
    /// the grid at its walk's cycles, a shadow packet at its builder's and each
    /// drawn body's draw, decode and tick as their own term, in place of the
    /// recordings' fitted line (`frame_clock::leaf_frame_work`), which priced a
    /// full party's battle-end and Done-band frames `10` to `20` hblanks over
    /// retail's. Off by default: Garmel's battle end takes retail's steps
    /// under it (`.980` to `.992`), but the ropeway's Done band and results
    /// hold then sit on the step-`2` edge where retail's ring holds `3`
    /// (`.990` to `.942`). The session sets it either way from
    /// `LEGAIA_BATTLE_LEAF_REGROUNDED`.
    pub battle_leaf_regrounded: bool,
    /// The battle census walks an effect part whose `+0x42` is raised
    /// through the table renderer's price (the actor render's far arm,
    /// `FUN_8002735C`) instead of the prim dispatcher's. The session sets it
    /// either way from `LEGAIA_BATTLE_FAR_ARM_PARTS`.
    pub battle_far_arm_parts: bool,
    /// Which machine's CD response timing a battle frame's cost reads while a
    /// CD-XA voice clip plays: PCSX-Redux's, where the clip player's stop
    /// watch polls the drive on two thirds of the CPU and a voiced arm's
    /// frames reach step `4`, or a console's, where the same polls take a
    /// sixteenth of it (`docs/subsystems/battle-stage-camera/frame-cost-cd.md`, "The CD stop
    /// watch"). PCSX-Redux's here, so every harness, film and comparison child
    /// prices a battle frame the way the recordings it scores against ran; the
    /// play hosts seat [`PLAY_BATTLE_CD_TIMING`], a console's, through
    /// [`play_cd_timing`]. The native session takes
    /// `LEGAIA_BATTLE_CD_TIMING=console` / `=pcsx-redux` over either, and the
    /// cast-sequence films `--console-cd`.
    pub battle_cd_timing: legaia_engine_battle_loop::frame_clock::CdTiming,
    /// On by default: run each battle frame for the span retail's
    /// `VSync(n)` gives its cost (`frame_clock::frame_span`), a clip-loaded
    /// frame at its work over the polls' share (`xa_loaded_frame_cost`), and
    /// the drive word and load window for the clip's read
    /// (`XA_READ_TAIL_VSYNCS`): the CD stop watch's wait. Off, an ordinary
    /// frame runs its step and a loaded one a single vsync past it. With the
    /// census ([`Self::battle_poly_frame_cost`]) it raises all four film sets
    /// and drops no cue (`docs/subsystems/battle-stage-camera/frame-cost-census.md`, "The
    /// census"). A timing model, not a fidelity knob, so [`Self::pin_retail`]
    /// leaves it alone; the native session takes `LEGAIA_BATTLE_FRAME_SPAN=0`
    /// / `=1` over the default.
    pub battle_frame_span_law: bool,
    /// On by default: price a battle frame's work from the primitives the
    /// frame links (`frame_clock::linked_frame_work`) in place of the action
    /// state's measured base and the draw load (a cast arm whose table names
    /// its step keeps it), and a clip-loaded frame at that work over the
    /// polls' share (`frame_clock::xa_polled_work_cost`). The count is the
    /// scene host's census of world state (`World::note_linked_polys`), the
    /// same on every host; without a count the tables stand. A timing model,
    /// not a fidelity knob; the native session takes
    /// `LEGAIA_BATTLE_POLY_COST=0` / `=1` over the default.
    pub battle_poly_frame_cost: bool,
    /// On by default: price every battle frame a command surface stands
    /// on (the round prompt, the ring, the Auto / Command prompt, the target
    /// cursors, the item and magic windows, the arts entry, the confirms)
    /// as retail's pacer does (`World::price_command_surface_frame`): the
    /// frame driver runs the menu SM, the action SM and the whole draw on
    /// each of them, and `FUN_80016B6C` stores each one's cost, so a full
    /// party's prompt runs on step `3` (`530..650` hblanks on the
    /// PCSX-Redux films). The frame's work is the census line plus the
    /// surface's own packets (`frame_clock::surface_frame_work`). Off, a
    /// prompt keeps the step the last action-SM pass left. A timing model,
    /// not a fidelity knob, so [`Self::pin_retail`] leaves it alone; the
    /// native session takes `LEGAIA_BATTLE_SURFACE_COST=0` / `=1` over the
    /// default.
    pub battle_surface_frame_cost: bool,
    /// Price the battle opening's passes (the entry sweep and the name hold)
    /// as the pacer `FUN_80016B6C` measures every frame: the passes ahead of
    /// the stage load at the frame driver's bare work, the rest on the
    /// frame's own price, so a full party's opening runs step `3` for about
    /// thirty passes after the load as retail's does. Off, the opening runs
    /// on the entry's step `2`. A timing model, not a fidelity knob, so
    /// [`Self::pin_retail`] leaves it alone; the retail comparison's
    /// lead-in lowers it with the other pricing it keeps out of the replay.
    pub battle_opening_frame_cost: bool,
    /// Deal a fight's opening `rand()` words to retail's sites
    /// (`docs/reference/open-rev-eng-threads.md`, the battle opening's rand
    /// order): the stage loader's draws stand behind the discards of the
    /// sweep passes ahead of it, the initiative keys are rolled at the round
    /// start, and a back attack's round starts on the pass its intro timer
    /// expires. On by default; off, the fight deals the loader's words and
    /// the initiative keys at entry. A timing model, so [`Self::pin_retail`]
    /// leaves it alone; the native session takes
    /// `LEGAIA_BATTLE_OPENING_RAND_ORDER=0` to lower it.
    pub battle_opening_rand_order: bool,
    /// Model the field's battle pre-stage (`World::tick_battle_prestage`):
    /// the music poller streams the party's battle files after a field entry
    /// and after a swap or side-band load lands, and in the retail-faithful
    /// load holds (`skip_load_holds` off) the staged mode switch and a
    /// departing door wait out its read in flight, as retail's poll of the
    /// drive does. On by default; a timing model, so [`Self::pin_retail`]
    /// leaves it alone; the native session takes
    /// `LEGAIA_FIELD_BATTLE_PRESTAGE=0` to lower it.
    pub field_battle_prestage: bool,
    /// The pass that commits a body's idle draws the idle's keyframe 0
    /// (`FUN_8004AD80` zeroes the node cursor on every commit path,
    /// `sh zero,0x68` at `0x8004B068`, and the draw decodes there), as the
    /// engine already does for every other commit
    /// (`World::show_committed_first_keyframe`). Off, that pass draws the
    /// outgoing clip's advanced pose. Retail's frame cadence only. On by
    /// default; the native session takes
    /// `LEGAIA_BATTLE_IDLE_COMMIT_KEYFRAME=0` to lower it.
    pub battle_idle_commit_first_keyframe: bool,
    /// Walk a turn pick's side-band seed on the applier's pass cadence
    /// (`World::step_sideband_passes`): the stage `ctx[+0x276]` the
    /// Done band's `0x51` floor waits on steps on pass boundaries, one
    /// applier pass after the transfer SM saw each slot's 33-sector read
    /// land on the drive's time
    /// (`legaia_engine_battle_vm::battle_action::sideband_turn_slot_landed`),
    /// so its length follows the frame step. Off, the stage stands for a
    /// fixed vsync count fitted at step `2`. On in a bare `World` and on both
    /// play hosts; the native session lowers it under
    /// `LEGAIA_BATTLE_SIDEBAND_PASSES=0`.
    pub battle_sideband_turn_passes: bool,
    /// Step each field frame by the frame time the field frame-cost model
    /// prices it at (`World::field_frame_features`, `field_frame_cost`)
    /// under retail's own law, `FUN_80016B6C`'s longest-of-sixteen against
    /// the hblank rungs over the field floor of `2`: a scene whose frames cost
    /// past `0x1FE` runs at `3`, as retail's `son` / `stone` / `kor3` do, and
    /// the frames after a scene load run on the load's long frame. On by
    /// default; off, the field holds the floor. A timing model, not a fidelity knob, so
    /// [`Self::pin_retail`] leaves it alone; the native session takes
    /// `LEGAIA_FIELD_FRAME_COST=0` / `=1` over the default.
    pub field_frame_cost: bool,
    /// On by default: while a field CD-XA one-shot reads (a voice line), price
    /// each field frame at its work under the clip's CD stop watch, as
    /// [`Self::battle_frame_span_law`] does a battle frame: the clip player
    /// `FUN_8003D53C` installs the same sequencer `FUN_8003D764`, whose polls
    /// run back to back from the CD interrupt for the whole read, so the
    /// frame stretches by their share of the CPU ([`Self::field_cd_timing`]:
    /// about two thirds on PCSX-Redux, `.065` on a console). Under
    /// PCSX-Redux's timing the drive word holds for the read tail as well
    /// (`xa_read_tail_vsyncs` of the clip's span). Off, a voiced
    /// field frame costs what it draws. A timing model, so
    /// [`Self::pin_retail`] leaves it alone; the native session takes
    /// `LEGAIA_FIELD_FRAME_SPAN=0` / `=1` over the default.
    pub field_frame_span_law: bool,
    /// Which machine's CD response time a voiced field frame reads under
    /// [`Self::field_frame_span_law`], apart from the battle's
    /// [`Self::battle_cd_timing`]. PCSX-Redux's here, so every harness, film
    /// and comparison child prices a field frame the way the recordings it
    /// scores against ran; the play hosts seat [`PLAY_FIELD_CD_TIMING`], a
    /// console's, so a voiced cutscene plays at a console's pace. The native
    /// session takes `LEGAIA_FIELD_CD_TIMING=pcsx-redux` / `=console` over
    /// either.
    pub field_cd_timing: legaia_engine_battle_loop::frame_clock::CdTiming,
    /// Count a placed object into the field frame cost only when the draw
    /// walk `FUN_8001ADA4` reaches its primitives: an actor holds it (the
    /// scene-init sweep's bound objects, and the window sweep's while its
    /// list holds them, whatever the host draws), the tile cull
    /// `FUN_801D79E8` passes it, and its origin's view depth under the
    /// frame's camera clears the walk's near reject
    /// ([`field_frame_cost::placed_near_rejected`](super::field_frame_cost::placed_near_rejected)).
    /// On by default; off, the count is the tile cull's over every
    /// placement, the count the model was fitted on. A timing model, not a
    /// fidelity knob, so [`Self::pin_retail`] leaves it alone; the native
    /// session takes `LEGAIA_FIELD_COST_PLACED_WALK=0` / `=1` over the
    /// default.
    pub field_cost_placed_walk: bool,
    /// Price a field frame off its own draw: the frame is priced as it opens
    /// and re-priced once its scripts have run, on the vsync after
    /// (`World::reprice_field_frame_in_flight`), since retail's frame time
    /// is the work of the frame that draws what its scripts staged (a morph
    /// a record arms, a model it swaps in). On by default; off, a frame
    /// costs what the frame before it drew. A timing model like
    /// [`Self::field_cost_placed_walk`], so [`Self::pin_retail`] leaves it
    /// alone; the native session takes `LEGAIA_FIELD_COST_OWN_DRAW=0` / `=1`
    /// over the default.
    pub field_cost_own_draw: bool,
    /// Under [`Self::field_cost_own_draw`], re-price the frame in flight
    /// through the view the camera's tick left on the vsync the frame opened
    /// (`legaia_engine_field::camera::Camera::publish_frame_view`) rather
    /// than the cull's view routed before it: retail's frame draws through
    /// the camera its own player tick moved. On by default; a timing model
    /// like [`Self::field_cost_placed_walk`], so [`Self::pin_retail`] leaves
    /// it alone; the native session takes `LEGAIA_FIELD_COST_FRAME_VIEW=0` /
    /// `=1` over the default.
    pub field_cost_frame_view: bool,
    /// A field scene's build keeps the previous scene's VRAM words wherever
    /// it uploads nothing (`psx_tim::Vram::carry_unwritten`): retail's GPU
    /// memory survives the load, so a CLUT-cell cycler's `StoreImage` reads
    /// the rows the scenes before left there (the New Game opening's
    /// `opstati` and `opurud` capture `opdeene`'s). On by default; it is
    /// what retail does, so [`Self::pin_retail`] leaves it alone; the native
    /// session takes `LEGAIA_FIELD_VRAM_CARRY=0` / `=1` over the default.
    pub field_vram_carry: bool,
    /// Under [`Self::derived_frame_cost`], price each decoration primitive by
    /// what its leaf does with it under the frame's camera (back face, near,
    /// off screen, linked) rather than at its kind's pooled outcome mix
    /// ([`field_deco_outcomes`](super::field_deco_outcomes)). On by default; a
    /// timing model like [`Self::field_cost_placed_walk`], so
    /// [`Self::pin_retail`] leaves it alone; the native session takes
    /// `LEGAIA_H_DECO_OUTCOMES=0` / `=1` over the default.
    pub field_cost_prim_outcomes: bool,
    /// Under [`Self::derived_frame_cost`], price three data-dependent loops
    /// by the path each step takes, counted off the disassembly, rather than
    /// at their profiled means: a decoration primitive's leaf
    /// ([`field_deco_outcomes`](super::field_deco_outcomes)), a
    /// decoration-loop cell outside the walk box, and the elevation-table
    /// scan a floor sample runs on a stair tile. On by default; a timing
    /// model like [`Self::field_cost_placed_walk`], so [`Self::pin_retail`]
    /// leaves it alone; the native session takes
    /// `LEGAIA_FIELD_COST_EXACT_PATHS=0` / `=1` over the default.
    pub field_cost_exact_paths: bool,
    /// Under [`Self::derived_frame_cost`], price a kingdom overworld's
    /// (`map01..map03`) frame by path rather than at its states' means: each
    /// ground cell by the exit `FUN_801F89B8` takes on it, the sweep's cells
    /// as the field's, and every sweep, placed-object and model primitive
    /// through PROT 0901's leaf bank with the curvature table's bend. On by
    /// default; a timing model like [`Self::field_cost_placed_walk`], so
    /// [`Self::pin_retail`] leaves it alone; the native session takes
    /// `LEGAIA_FIELD_COST_OVERWORLD_PATHS=0` / `=1` over the default.
    pub field_cost_overworld_paths: bool,
    /// Under [`Self::derived_frame_cost`], price the actor tick passes by
    /// what each entry runs, rather than at class means over a count of the
    /// live channels: every script actor and placed object by its cull,
    /// height and clip arms, the ambient emitter by its gate, and the pager's
    /// idle call on a frame with no box
    /// ([`World::field_tick_path_cycles`](super::World::field_tick_path_cycles)).
    /// On by default; a timing model like [`Self::field_cost_placed_walk`],
    /// so [`Self::pin_retail`] leaves it alone; the native session takes
    /// `LEGAIA_FIELD_COST_TICK_PATHS=0` / `=1` over the default.
    pub field_cost_tick_paths: bool,
    /// Under [`Self::derived_frame_cost`], price the field party HUD's panel
    /// into the frame whose player tick builds it (`FUN_801D0D38`, a host's
    /// [`World::note_field_hud_drawn`](super::World::note_field_hud_drawn)).
    /// On by default; a timing model like [`Self::field_cost_placed_walk`],
    /// so [`Self::pin_retail`] leaves it alone; the native session takes
    /// `LEGAIA_FIELD_COST_HUD=0` / `=1` over the default.
    pub field_cost_hud: bool,
    /// Under [`Self::derived_frame_cost`], price the dialogue reading box
    /// into every frame the pager draws one (`FUN_801D84D0`, an actor tick:
    /// the skin, the rows and their glyphs). A timing model like
    /// [`Self::field_cost_hud`], so [`Self::pin_retail`] leaves it alone; the
    /// native session takes `LEGAIA_FIELD_COST_BOX=0` / `=1` over the default.
    /// On by default, with the actor and placed outcomes and the object
    /// paths ([`Self::field_cost_actor_outcomes`]): the four together take
    /// the cutscene films' camera rows off from `21536` to `19618` vsyncs
    /// and land `garmel`'s Zeto line on retail's frames under the loaded
    /// frames' own law (docs/subsystems/engine.md, "The dialogue box").
    pub field_cost_box: bool,
    /// Under [`Self::derived_frame_cost`], price the narration crawl's
    /// roller (`FUN_80037174`, an actor tick) into every frame a crawl is
    /// up: its drawn lines and their bytes, and the retired pages each pass
    /// walks past. A timing model like [`Self::field_cost_box`], so
    /// [`Self::pin_retail`] leaves it alone; the native session takes
    /// `LEGAIA_FIELD_COST_CRAWL=0` / `=1` over the default.
    pub field_cost_crawl: bool,
    /// Under [`Self::field_cost_score_notes`], hold a field frame for the
    /// note-ons of the vblank it opens on: the handler runs before the
    /// pacer's `VSync(step)` returns, so the burst delays the frame's end
    /// and stays out of its ring sample (`World::delay_frame_for_opening_score`).
    /// A timing model, so [`Self::pin_retail`] leaves it alone; the native
    /// session takes `LEGAIA_FIELD_COST_SCORE_OPENING=0` / `=1` over the
    /// default.
    pub field_cost_score_opening: bool,
    /// Under [`Self::derived_frame_cost`], charge a field frame the sector
    /// interrupts of a CD data read streaming through it (the swap poller's
    /// payload read, either slot's): one data-ready interrupt a
    /// double-speed sector (`World::field_cd_read_streaming`, or the read's
    /// own schedule on PCSX-Redux's drive). A timing
    /// model, so [`Self::pin_retail`] leaves it alone; the native session
    /// takes `LEGAIA_FIELD_COST_CD_SECTORS=0` / `=1` over the default.
    pub field_cost_cd_sectors: bool,
    /// Under [`Self::field_cost_score_notes`], charge a field frame the
    /// score calc's channel volume / pan changes and pitch bends of each
    /// vblank its time spans, beside its note-ons
    /// (`World::note_score_vsync_events`). A timing model, so
    /// [`Self::pin_retail`] leaves it alone; the native session takes
    /// `LEGAIA_FIELD_COST_SCORE_EVENTS=0` / `=1` over the default.
    pub field_cost_score_events: bool,
    /// Under [`Self::derived_frame_cost`], price each live field clone
    /// (`4C 14`, the after-image a record bursts behind an actor) as a draw
    /// of the body it copied: the clone keeps the source's record pointer
    /// (`FUN_801D835C`), and the draw walk draws it as a model.
    /// `retail-exec actor-draws` inside `kor5` `P2[3]`'s burst (a film state
    /// at vsync `1436`, eleven frames on) walks five clones of `275`
    /// primitives at `57255..63744` cycles each, `+155` hblanks over the
    /// burst. On by default; the native session takes
    /// `LEGAIA_FIELD_COST_CLONES=0` / `=1` over the default.
    pub field_cost_clones: bool,
    /// Under [`Self::derived_frame_cost`], price a placement model or placed object whose
    /// `+0x7A` is raised (field-VM `43 07`) through the shatter renderer
    /// `FUN_80029888` / `FUN_80029DD8` (`FUN_8001B964` at `0x8001BD70`)
    /// rather than the dispatcher: about five times a plain draw's work.
    /// `noaru` `P2[31]`'s tree body costs `325200` cycles a frame while it
    /// breaks up, and a voiced line's CD polls stretch that frame past its
    /// fifth vsync. On by default; the native session takes
    /// `LEGAIA_FIELD_COST_SHATTER=0` / `=1` over the default.
    pub field_cost_shatter: bool,
    /// Under [`Self::derived_frame_cost`], price a model whose draw tint's
    /// blend `+0x78` is non-zero (op `4C 81`) on the depth-cued leaves: the
    /// dispatcher `FUN_80043390` takes that handler set whenever its `a2`
    /// (the actor's `+0x78`) is non-zero, not only for a colour word with a
    /// mode byte. `bubu2` `P2[2]`'s tinted party and bodies cost `198..244`
    /// cycles a gouraud primitive there against the opaque leaves'
    /// `104..125`. On by default; the native session takes
    /// `LEGAIA_FIELD_COST_TINT_BANK=0` / `=1` over the default.
    pub field_cost_tint_bank: bool,
    /// Under [`Self::derived_frame_cost`] and [`Self::field_cost_prim_outcomes`],
    /// price a placed object's primitives by what their leaf does with them
    /// under the frame's camera, as the decoration's are, instead of at the
    /// kind's pooled mix: the case-5 draw composes the record's angles
    /// through `FUN_80026988` as the decoration pass does, and a cull radius
    /// takes the same off-screen-tested depth-cued leaves. The opening's
    /// `town01` links `275` of its `513` kind-`17` placed quads on its first
    /// frame (`316` cycles each) where the pool prices `188`, and its actor
    /// pass reads `274` hblanks against retail's `289` (`257` pooled). On
    /// by default with the box term and the actor outcomes: alone it moves
    /// `bubu2` `P2[2]` onto retail's step `3` where the pool ran `2`, and
    /// the lag that step had been hiding sends the record past an
    /// actor-flag window (`AD 17 08` at `+0x080D`) a loop late. The native
    /// session takes `LEGAIA_FIELD_COST_PLACED_OUTCOMES=0` / `=1` over the
    /// default.
    pub field_cost_placed_outcomes: bool,
    /// Under [`Self::derived_frame_cost`] and [`Self::field_cost_prim_outcomes`],
    /// price a field model's depth-cued primitives by what their leaf does
    /// with them under the frame's camera (linked, rejected, off-screen
    /// tested), as the decoration's are, instead of at the kind's pooled mix,
    /// on the shape the frame draws: each placement's spawn mesh cut to its
    /// clip's bone count, moved by its op-`0x4B` morph and posed at the live
    /// clip (the world's clip player), and the player's model at the pose its
    /// clip emitted, at the actor's position and heading. On `bubu2`'s state
    /// at vsync `2500` the player, the two party heads and the three
    /// morphing bodies each price within `3%` of retail's own figure
    /// (`retail-exec actor-draws`; the bodies' rest shapes read `14k`
    /// cycles under each), and the actor pass `1.1%` under retail's, the
    /// four placed meshes short. On by default with the box term
    /// ([`Self::field_cost_box`]), the placed outcomes and the object paths:
    /// without the placed meshes' outcomes `bubu2` `P2[2]`'s frames stay
    /// under the second vblank and it meets its `AD 17 08` a clip loop late
    /// (`+100`). The native session takes
    /// `LEGAIA_FIELD_COST_ACTOR_OUTCOMES=0` / `=1` over the default.
    pub field_cost_actor_outcomes: bool,
    /// Under [`Self::derived_frame_cost`], price each posed model object by
    /// the path the model draw `FUN_8001B964` takes on it rather than at the
    /// ten profiled states' mean (`919` cycles): the frame blender
    /// `FUN_8001BE80`'s plain read (`429`), its blend arm
    /// (`0x8001BF84..0x8001C1D0`, `+400`) when the clip's blend gate is up,
    /// and one turn call for each non-zero posed angle (`0x8001BB8C..
    /// 0x8001BBE8`: `+135` / `+125` / `+141` for x / y / z), the
    /// `retail-exec field-units` object classes. `nilboa` `P2[11]`'s player
    /// and party bodies run `1228` an object at vsync `430`, forty of them.
    /// On by default with the outcome terms (alone it moves `bubu2` `P2[2]`
    /// a clip loop late); the native session takes
    /// `LEGAIA_FIELD_COST_OBJECT_PATHS=0` / `=1` over the default.
    pub field_cost_object_paths: bool,
    /// Under [`Self::derived_frame_cost`], price the field ripple's band
    /// emitter `FUN_801D7EA0` on a frame it draws (`World::field_ripple`):
    /// `56` hblanks, which `ropeway` `P2[31]`'s frames carry from vsync `38`
    /// on retail; priced, its frames land within `2..8` of retail's ring
    /// where they read `50` under. On by default, with the pager on the game
    /// frames ([`Self::pager_frame_phase`]) and the cross-fades priced
    /// ([`Self::field_cost_clut_fades`]): alone it moved `uru` `P2[34]`'s
    /// last op from `7` to `12` vsyncs early, because the unpriced frames
    /// had paged its first boxes a frame late. The native session takes
    /// `LEGAIA_FIELD_COST_RIPPLE=1` / `=0` over the default.
    pub field_cost_ripple: bool,
    /// Under [`Self::derived_frame_cost`], price a mode-4 VRAM scroller part
    /// by whether its period fired on the frame's tick
    /// (`AmbientPart::scroll_fired`) rather than at the class mean: the tick
    /// that rotates the strip runs its `MoveImage` passes (`5305` cycles on
    /// `retail-exec actor-ticks`), the one that waits only the arm (`720`).
    /// `tunnelc` `P2[14]`'s camera cut lands on a frame both of its scrollers
    /// fire. The native session takes `LEGAIA_FIELD_COST_SCROLL_FIRE=1` /
    /// `=0` over the default.
    pub field_cost_scroll_fire: bool,
    /// Under the field frame-cost model, price the swap poller's stage-6
    /// pass (the re-attach `FUN_80026478`) on the frame after a track's
    /// install ([`super::field_frame_cost::BGM_STAGE6_PASS_CYCLES`]), by the
    /// voices a score has keyed. On by
    /// default; the native session takes `LEGAIA_FIELD_COST_BGM_REATTACH=0`.
    pub field_cost_bgm_reattach: bool,
    /// Under the field frame-cost model, price each live `4C 61` CLUT
    /// cross-fade's job on the frame it runs
    /// ([`super::field_frame_cost::CLUT_CROSS_FADE_CALL_CYCLES`]). The native
    /// session takes `LEGAIA_FIELD_COST_CLUT_FADES=0` / `=1` over the default.
    pub field_cost_clut_fades: bool,
    /// Under [`Self::field_cost_clut_fades`], price a cross-fade's first
    /// frame at the stepper's set-up arm
    /// ([`super::field_frame_cost::CLUT_CROSS_FADE_ARM_CYCLES`]): the two
    /// `StoreImage` reads and the delta build it runs once. On by default;
    /// the native session takes `LEGAIA_FIELD_COST_CLUT_FADE_ARM=0` / `=1`
    /// over the default.
    pub field_cost_clut_fade_arm: bool,
    /// The dialog pager's calls run on the game frames
    /// ([`crate::world::narration::pager_call_on_game_frame`]). On by
    /// default: over the cutscene films the summed last-op lag falls `155`
    /// to `148` vsyncs (`teien` `P2[1]` `6` to `0`, `noaru` `P2[31]` `20` to
    /// `14`, `jouind` `P2[4]` `4` to `0`); films that already ran early on
    /// the frame cost lose the late page that hid it (`korb3` `P2[2]` `-3`
    /// to `-6`, `conc2` `P2[12]` `2` to `-5`). The native session takes
    /// `LEGAIA_PAGER_FRAME_PHASE=0` / `=1` over the default.
    pub pager_frame_phase: bool,
    /// Under [`Self::derived_frame_cost`], charge a field frame the
    /// interrupts of the vblanks its time spans, a whole vblank's or none
    /// ([`field_frame_units::frame_interrupt_x100`](super::field_frame_units::frame_interrupt_x100)),
    /// rather than a share of one per hblank of work. On by default; a
    /// timing model like [`Self::field_cost_placed_walk`], so
    /// [`Self::pin_retail`] leaves it alone; the native session takes
    /// `LEGAIA_FIELD_COST_IRQ_COUNT=0` / `=1` over the default.
    pub field_cost_irq_count: bool,
    /// Under [`Self::field_cost_irq_count`], count a frame's vblanks from
    /// its `VSync` return, a vblank handler into the vsync
    /// ([`field_frame_units::VSYNC_RETURN_OFFSET_X100`](super::field_frame_units::VSYNC_RETURN_OFFSET_X100)):
    /// a frame takes the next vblank once its work passes about `250`
    /// hblanks rather than `261`, as retail's frame times read. On by
    /// default: the cutscene films' summed last op falls `61` to `44`,
    /// widest `104` to `88`, camera vsyncs off `15461` to `12817`
    /// (`nilboa` `P2[11]` and `bylon` `P2[17]` land every op). A timing
    /// model, so [`Self::pin_retail`] leaves it alone; the native session
    /// takes `LEGAIA_FIELD_COST_VSYNC_RETURN=0` / `=1` over the default.
    pub field_cost_vsync_return: bool,
    /// Price a clip-arm model's quads apart from its triangles
    /// (`field_frame_units::CLIP_QUAD_CYCLES`). On by default; a timing
    /// model, so [`Self::pin_retail`] leaves it alone; the native session
    /// takes `LEGAIA_FIELD_COST_CLIP_QUADS=0` / `=1` over the default.
    pub field_cost_clip_quads: bool,
    /// Under [`Self::derived_frame_cost`], charge a field frame the score's
    /// note-ons in the vblanks its time spans: the vblank handler runs the
    /// score calc `FUN_80062F98`, and each note it keys costs the note
    /// trigger `FUN_80066308`, so a burst lands whole in the frame that spans
    /// it ([`World::note_score_vsync`](super::World::note_score_vsync),
    /// [`field_frame_units::SCORE_NOTE_ON_CYCLES`](super::field_frame_units::SCORE_NOTE_ON_CYCLES)).
    /// On by default, with [`Self::field_cost_sprite_vm`]: the bursts land
    /// on retail's vsyncs, and with the sprite parts' ticks priced by their
    /// passes the frames around them price at retail's, so a burst crosses
    /// the rungs retail's do (`korout_field_door_hop` `142` of `142`). A
    /// timing model like
    /// [`Self::field_cost_placed_walk`], so [`Self::pin_retail`] leaves it
    /// alone; the native session takes `LEGAIA_FIELD_COST_SCORE_NOTES=1` /
    /// `=0` over the default.
    pub field_cost_score_notes: bool,
    /// Under [`Self::field_cost_score_notes`], price the score's volume fade:
    /// a timed release's arm (op `0x35` sub-op `5`, `FUN_800267A8`) starts a
    /// decrescendo through `FUN_80062004`, and while it runs every vblank's
    /// score calc `FUN_80062F98` costs `24551` cycles against `7625`
    /// (`retail-exec frame-cost --interrupts --calls` on `korb3` `P2[2]`
    /// walk-film states at vsyncs `640`, `700` and `760`), so a frame that
    /// spans a vblank of the fade pays it
    /// ([`field_frame_units::SCORE_FADE_X100`](super::field_frame_units::SCORE_FADE_X100)).
    /// On by default; the native session takes `LEGAIA_FIELD_COST_SCORE_FADE=0`
    /// to lower it.
    pub field_cost_score_fade: bool,
    /// Under [`Self::derived_frame_cost`], price each sprite-arm part by
    /// what the draw walk does with it: built and dropped at the near reject
    /// on its view depth, drawn as one quad, or drawn as a keyframe part's
    /// sheets (`FUN_8001ADA4`, `0x8001B160..0x8001B1DC`), rather than at one
    /// mixed price. On by default; a timing model like
    /// [`Self::field_cost_placed_walk`], so [`Self::pin_retail`] leaves it
    /// alone; the native session takes `LEGAIA_FIELD_COST_SPRITE_NEAR=0` /
    /// `=1` over the default.
    pub field_cost_sprite_near: bool,
    /// Seat the parts a scripted-scene program stages
    /// (`FUN_801D4A60`'s `FUN_80021B04` calls, the travel arts' sparkles and
    /// rings) in the ambient pool, where they tick, draw and cost what
    /// retail's do ([`crate::world::World::stage_program_part`]). On by
    /// default; retail behaviour, so [`Self::pin_retail`] leaves it on; the
    /// native session takes `LEGAIA_PROGRAM_PARTS=0` to count the stages
    /// without seating them.
    pub program_parts: bool,
    /// Under [`Self::derived_frame_cost`], price a default-arm part by its
    /// build's shape (a shape-`2` fan writes six vertices a packet), the
    /// static arm's camera-relative matrix on a part off the column price,
    /// and PROT 0901's leaf bank on a kingdom overworld. On by default; a
    /// timing model like [`Self::field_cost_static_arm_paths`], so
    /// [`Self::pin_retail`] leaves it alone; the native session takes
    /// `LEGAIA_FIELD_COST_DEFAULT_ARM_PATHS=0` / `=1` over the default.
    pub field_cost_default_arm_paths: bool,
    /// Free a halted ambient part where the actor-list walk reaches it, on
    /// the second walk to find it halted (`FUN_8002519C`, `0x800251E8..
    /// 0x8002521C`), so its slot stays in the pool count the move VM's
    /// guards read until then. Retail behaviour, on by default; the native
    /// session takes `LEGAIA_PART_TEARDOWN_WALK=0` to free every halted
    /// part ahead of the walk.
    pub part_teardown_walk: bool,
    /// Under [`Self::derived_frame_cost`], price each sprite-arm part's tick
    /// by its move-VM call: the waiting tick's own cycles plus a price a
    /// pass of the dispatch loop its last tick ran, rather than one mean
    /// that holds a running part's passes. On by default; a timing model like
    /// [`Self::field_cost_sprite_near`], so [`Self::pin_retail`] leaves it
    /// alone; the native session takes `LEGAIA_FIELD_COST_SPRITE_VM=0` /
    /// `=1` over the default.
    pub field_cost_sprite_vm: bool,
    /// Under [`Self::derived_frame_cost`], price a default-arm part's tick
    /// (draw kind `4`, `+0x9E & 0x6000` clear) as [`Self::field_cost_sprite_vm`]
    /// prices a sprite-arm part's: the waiting tick plus a price a pass of
    /// the move-VM dispatch loop, since both run the one part tick
    /// `FUN_80021DF4`. On by default
    /// (`docs/subsystems/engine/decided-defaults.md`); a timing model, so [`Self::pin_retail`] leaves it alone; the native
    /// session takes `LEGAIA_FIELD_COST_DEFAULT_ARM_VM=0` / `=1` over the
    /// default.
    pub field_cost_default_arm_vm: bool,
    /// Under [`Self::derived_frame_cost`], price a default-arm column part
    /// by the static arm's paths: the scaled matrix set-up, the
    /// camera-relative node's matrix and the on-screen probe's exit
    /// (`field_frame_units::STATIC_ARM_SCALED_CYCLES` and its siblings). On
    /// by default; a timing model, so [`Self::pin_retail`] leaves it alone;
    /// the native session takes `LEGAIA_FIELD_COST_STATIC_ARM_PATHS=0` /
    /// `=1` over the default.
    pub field_cost_static_arm_paths: bool,
    /// Under [`Self::field_cost_placed_outcomes`], price a placed object
    /// off its actor's live words rather than its record's spawn values: the
    /// render scale `+0x72` its vertices are projected at (`0` links every
    /// primitive) and the colour word `+0x74` that picks its leaves. A timing
    /// model, so [`Self::pin_retail`] leaves it alone; the native session
    /// takes `LEGAIA_FIELD_COST_PLACED_LIVE=0` / `=1` over the default.
    pub field_cost_placed_live: bool,
    /// Price the scene's CLUT-walk actors' draw-list entries, by whether each
    /// copies its cell on the frame. A timing model, so [`Self::pin_retail`]
    /// leaves it alone; the native session takes
    /// `LEGAIA_FIELD_COST_CLUT_WALK=0` / `=1` over the default.
    pub field_cost_clut_walk: bool,
    /// Under [`Self::derived_frame_cost`], price a plain part's tick by its
    /// wait and its move-VM passes, and charge an op-`0x25` child's seat and
    /// first run to the frame whose tick spawns it, rather than one mean
    /// over both. Off by default (its constants are one scene's, and it
    /// moves `conc2` `P2[12]` off retail's steps;
    /// `docs/subsystems/engine/decided-defaults.md`); a timing model, so
    /// [`Self::pin_retail`] leaves it alone; the native session takes
    /// `LEGAIA_FIELD_COST_PLAIN_PART_VM=0` / `=1` over the default.
    pub field_cost_plain_part_vm: bool,
    /// Under [`Self::field_cost_box`], price the option picker's own window
    /// beside the dialogue box: its frame and its rows. On by default; a
    /// timing model, so [`Self::pin_retail`] leaves it alone; the native
    /// session takes `LEGAIA_FIELD_COST_PICKER=0` / `=1` over the default.
    pub field_cost_picker: bool,
    /// Under the score's note term, charge the flush `FUN_80065BAC` a voice
    /// a keyed tone (a layered note's extra tones with its note-ons) rather
    /// than a voice a note-on: `koin1b` `P2[5]`'s section start keys nine
    /// tones from eight notes and the next vblank's flush writes ten voices
    /// at `995` cycles. The native session takes
    /// `LEGAIA_FIELD_COST_SCORE_FLUSH_VOICES=0` / `=1` over the default.
    pub field_cost_score_flush_voices: bool,
    /// Under [`Self::derived_frame_cost`], price the frame driver's work
    /// outside the passes at the figure the film states measure (`5.5`
    /// hblanks, or the recompiler's under
    /// [`Self::field_cost_recompiler_core`]) rather than the ten-state fit's
    /// `4`. On by default; the native session takes
    /// `LEGAIA_FIELD_COST_OTHER_MEASURED=0` / `=1` over the default.
    pub field_cost_other_measured: bool,
    /// Price a routine by the path each call takes, counted block by block
    /// off the listing, in place of a mean a unit: the fog walk
    /// (`FogPool::walk_cycles`), the score's fade, the locked player's
    /// contact scan, an actor's motion program and record contexts, a placed
    /// object's static arm, a sprite part's probe and leaf, the decoration
    /// cells the window drops or turns to the camera, a sorted ground cell's
    /// corner maximum, and the returns of the dispatcher and its leaves. On
    /// by default, together with [`Self::field_cost_recompiler_core`] and
    /// [`Self::field_cost_other_measured`]
    /// (`docs/subsystems/engine/decided-defaults.md`); a timing model, so
    /// [`Self::pin_retail`] leaves it alone; a session takes
    /// `LEGAIA_FIELD_COST_COUNTED_PATHS=0` / `=1` over the default.
    pub field_cost_counted_paths: bool,
    /// Under [`Self::derived_frame_cost`], price a field frame on the clock
    /// of PCSX-Redux's recompiler, which the walk films run on, rather than
    /// its interpreter's: the accesses it does not charge come off each
    /// part's cycles, and a vblank costs what that core measures. A timing
    /// model, so [`Self::pin_retail`] leaves it alone; the native session
    /// takes `LEGAIA_FIELD_COST_RECOMPILER_CORE=0` / `=1` over the default.
    pub field_cost_recompiler_core: bool,
    /// Under [`Self::field_cost_vsync_return`], count a field frame's length
    /// from the `VSync` return too: a frame whose price plus the return's
    /// offset reaches the vblank that ends its step runs a vsync longer.
    /// On by default; a timing model, so [`Self::pin_retail`] leaves it
    /// alone; the native session takes `LEGAIA_FIELD_COST_WALL_FROM_RETURN=0`
    /// / `=1` over the default.
    pub field_cost_wall_from_return: bool,
    /// Price a kingdom overworld's frames (`map01..map03`) under the field
    /// model's law, off the overworld's own cost table: PROT 0901's sweep
    /// and ground emitter, the actor passes and the fog walk. On by default;
    /// off, the overworld runs at the pin of `3` its walked frames measure.
    /// A timing model like [`Self::field_cost_placed_walk`], so
    /// [`Self::pin_retail`] leaves it alone; the native session takes
    /// `LEGAIA_WORLD_MAP_FRAME_COST=0` / `=1` over the default.
    pub world_map_frame_cost: bool,
    /// Step each fishing-venue frame by the frame time its phase prices it at
    /// (`legaia_engine_fishing::fishing::PondPacer`) under retail's own law,
    /// `FUN_80016B6C`'s longest-of-sixteen over the venue's floor of `2`: the
    /// shore, a reeled wait and the fight run at `3`, an idle line and the
    /// plate at `2`, the catch close-up at `4`, as the PCSX-Redux films read
    /// them; on a console's timing ([`Self::field_cd_timing`]) the price is
    /// `CONSOLE_WORK_PER_MILLE` of that and the shore and the line hold `2`. On by default; off, every frame holds the floor, a game frame
    /// every second vsync. A timing model, not a fidelity knob, so
    /// [`Self::pin_retail`] leaves it alone; the native session takes
    /// `LEGAIA_FISHING_FRAME_COST=0` / `=1` over the default.
    pub fishing_frame_cost: bool,
    /// Diagnostic, off by default: [`Self::battle_poly_frame_cost`] reads the
    /// native window's own count of its drawn table
    /// (`World::note_drawn_polys`) in place of the census, the window-only
    /// source the census replaces. The native session raises it from
    /// `LEGAIA_BATTLE_POLY_SOURCE=window`.
    pub battle_poly_window_count: bool,
    /// Open the legacy **saved-chain list**
    /// ([`legaia_engine_battle::battle_arts::BattleArtsSession`] over
    /// `World::party.saved_chains`) from the command ring's Arts arm instead
    /// of retail's per-press directional command input (`FUN_801D0748`
    /// state `0x50`). Off by default and off under [`Self::pin_retail`]:
    /// retail has no saved-chain list. The native session raises it from
    /// `LEGAIA_ARTS_SAVED_LIST=1`, the browser play page from its
    /// `set_arts_saved_list` switch.
    pub arts_saved_list: bool,
    /// Ledge-hop landing guard (enhancement, **on** by default): refuse a
    /// field ledge hop whose landing point the walk could not leave in any
    /// direction. Retail does not test the landing - the classifier
    /// `FUN_801d1878` checks only the wall bits at `2s` and `3s` and the
    /// actor sweep there, and the arc (`FUN_801d2404` / `FUN_801d5c08`)
    /// writes the Bezier into the player with no collision - so a diagonal
    /// step-up hop can set the player in the corner of a raised pocket whose
    /// walls the leading-edge probes then refuse on all four sides (`jouind`
    /// at `(2880, 2886)`), with no step left to start another hop. Off is
    /// retail's unguarded hop.
    pub hop_landing_guard: bool,
    /// A Cross press while the slot machine counts a win in banks the rest
    /// of the tally at once (port, on by default;
    /// `SlotMachine::set_quick_collect`). Retail's payout state reads no pad
    /// (`FUN_801cf0d8` state 4, `0x801CF888..0x801CF940`): the tally moves on
    /// every odd frame and the caption holds `0x79` frames whatever is
    /// pressed, which is what off runs and what the slot machine film pairs.
    pub slot_quick_collect: bool,
    /// Skip the CD-wait black holds around the pause menu and behind a door
    /// (port, on by default): retail holds the screen while the menu overlay
    /// loads after the wipe (`LOAD_HOLD_OPEN_VSYNCS`) and while the field
    /// overlay reloads after a close (`LOAD_HOLD_CLOSE_VSYNCS`,
    /// `legaia_engine_system::pause_wipe`), and while a door's field init
    /// loads the next scene (`World::field_init_hold`,
    /// `legaia_engine_system::mode_entry_init::door_field_init_hold_vsyncs`).
    /// Off, under `pin_retail`, runs the holds as the captures measure them,
    /// and with them the black waits around the Load and Save screens
    /// (`SaveSelectSession::open_from_menu`), which are no loads.
    pub skip_load_holds: bool,
    /// The game reads the pad on the vsync it is pressed (port, on by
    /// default). Retail samples the libpad buffer once a frame, at the end of
    /// the frame body (`jal 0x8001822C` at `0x80017034` in `FUN_80016B6C`,
    /// ahead of the `VSync` wait), and the next frame reads that sample, so a
    /// press reaches game logic two vsyncs late at the field's and the
    /// overworld's frame steps and a press shorter than a frame can fall
    /// between two samples ([`crate::world::pad_latency`]). Off, under
    /// `pin_retail`, the world runs that pipeline.
    pub immediate_pad: bool,
    /// The player's walk pays each game frame's step out over the frame's
    /// vsyncs (port, on by default: the figure moves every vsync, 60 updates
    /// a second). Retail commits the whole step on the frame (`FUN_801D01B0`
    /// runs once a game frame from the actor pass), so its figure moves `16`
    /// units every two vsyncs in a town and `10` every three on the
    /// overworld, and reaches a trigger tile or an encounter crossing with
    /// the frame's whole step taken; off, under `pin_retail`, the port does
    /// the same.
    pub smooth_walk: bool,
    /// The L1 map display runs every vsync (port, on by default) at retail's
    /// speeds: the held d-pad pans a tile per five vsyncs a fifth of a tile
    /// at a time, the fades take retail's time stepped a vsync at a time,
    /// and the pad is read every vsync, so no tap falls between frames.
    /// Retail draws the survey a frame every five vsyncs (its `0x2BC` cost
    /// cap) and steps everything on that clock; off, under `pin_retail`, the
    /// port does the same ([`crate::world::World::pace_map_display`]).
    pub smooth_map_display: bool,
    /// A scripted camera glide draws every vsync (port, on by default).
    /// Retail's op-`0x45` mover (`FUN_801DC0BC`) steps its progress once a
    /// game frame by the frame step, so an authored pan or ease moves a
    /// whole step at a time and holds between - 15 poses a second at the
    /// step `4` a heavy shot runs at. On, the hosts draw the vsyncs between
    /// on the line to the pose the next frame stores, a vsync further along
    /// each (`Camera::led_delta`); the camera globals, the simulation and
    /// everything it reads keep the stepped pose. A battle's camera has no
    /// fixed next pose, so its draw runs one battle frame behind instead,
    /// the camera, every body's root and every body's pose stepped on one
    /// phase ([`crate::world::BattlePresent`]). Off, under `pin_retail`,
    /// the frame draws the stored pose, as retail does.
    pub smooth_camera: bool,
    /// The field's bodies draw every vsync (port, on by default). Retail
    /// steps a scripted walker, an NPC's walk leg and every actor's clip once
    /// a game frame (the actor-list walk `FUN_8002519C`), so a cutscene's
    /// walkers move a whole step on the vsync a frame opens and stand on the
    /// two or three between - 15 to 30 updates a second. On, the hosts draw
    /// every field body (the player, the placed NPCs and props), the
    /// player's pose and every NPC's clip one game frame behind, stepped by the share of the
    /// frame already shown, and a follow focus pinned onto the player follows
    /// the drawn player ([`crate::world::FieldPresent`]); a body placed
    /// rather than moved, or one that already moves every vsync (the smooth
    /// walk), draws live. The simulation and everything it reads keep the
    /// stepped records. Off, under `pin_retail`, the frame draws the stored
    /// bodies, as retail does.
    pub smooth_actors: bool,
    /// Shiny Seru (port gameplay feature, the engine twin of the patcher's
    /// `--shiny-seru`): each battle entry rolls
    /// [`legaia_engine_battle::seru_state::SeruState::shiny_chance_pct`] for one
    /// capturable enemy spawning shiny. On by default; off under
    /// [`Self::pin_retail`], where the roll - and the `rand()` draw it takes
    /// at battle entry, which retail never makes - is skipped entirely.
    pub shiny_seru: bool,
    /// Rebuild behind every hit of the battle edge's memos
    /// (`SceneHost::battle_stage_resources`, the party-form memo) and panic on
    /// a difference. A check, and slow: off unless a host raises it, the native
    /// hosts from `LEGAIA_BATTLE_MEMO_VERIFY`, the page from `set_battle_memo_verify`.
    pub battle_memo_verify: bool,
    /// Run-away EXP (the engine twin of the patcher's `--flee-exp`): a
    /// successful escape banks [`FLEE_EXP_PCT`] percent of the fled
    /// formation's listed EXP into every party member's cumulative XP. Off by
    /// default and under [`Self::pin_retail`]: retail awards nothing for
    /// running.
    pub flee_exp: bool,
    /// EXP multiplier, in permille (the engine twin of the patcher's
    /// `--exp-scale`): each monster's base EXP reward is scaled by this
    /// before the victory payout sums it, with the patcher's arithmetic
    /// ([`scale_exp_permille`]). [`EXP_RATE_RETAIL`] (`1000`) is retail and
    /// the default; [`Self::pin_retail`] restores it.
    pub exp_rate_permille: u16,
    /// Gold multiplier, in permille (the engine twin of the patcher's
    /// `--gold-scale`): each monster's base gold reward is scaled by this
    /// before the victory payout halves and sums it, with the patcher's
    /// arithmetic ([`scale_gold_permille`]). [`GOLD_RATE_RETAIL`] (`1000`) is
    /// retail and the default; [`Self::pin_retail`] restores it.
    pub gold_rate_permille: u16,
    /// Fortress encounter fix (the engine twin of the patcher's
    /// `--fortress-encounter-fix`): in Jette's Absolute Fortress
    /// ([`FORTRESS_ENCOUNTER_SCENES`]) the encounter condition walk reads
    /// system flag [`FORTRESS_STALE_FLAG`] as clear, so a save that left the
    /// Floating Castle with under a minute on its clock keeps its random
    /// battles and its Door of Light there. A healthy save never has the flag
    /// set there, so it plays the same either way. On by default; off under
    /// [`Self::pin_retail`].
    pub fortress_encounter_fix: bool,
    /// Tetsu spar order fix (a port softlock fix with no patcher flag yet):
    /// in Rim Elm ([`TETSU_SPAR_SCENE`]) the field VM reads system flag
    /// [`TETSU_SPAR_COUNTED_FLAG`] as set once both the spar
    /// ([`TETSU_SPAR_FOUGHT_FLAG`]) and the measuring
    /// ([`TETSU_MEASURED_FLAG`]) are, so a spar fought before the measuring
    /// still lets Tetsu start the hunters' return. Retail raises the counted
    /// flag only when the spar ends after the measuring, and nothing raises
    /// it later: a player who spars first can never leave Rim Elm. A game
    /// played in retail's order plays the same either way. On by default;
    /// off under [`Self::pin_retail`].
    pub tetsu_spar_fix: bool,
    /// Enemy-item cursor fix: the battle Item window's single-enemy picker
    /// (the Point Card and the Lippian Flute) walks the monster row only, so
    /// neither can be aimed at an ally. Off, the picker is retail's
    /// (`BattleState::item_enemy_ring`): its ring is built around
    /// the acting member's stored target before that target is checked, so a
    /// heal aimed at an ally last turn leaves the ally one Left from the
    /// first monster, and the confirm takes it - the Point Card then writes
    /// HP with no readout seed and parks the action in state `0x51` (unless
    /// [`Self::hp_readout_guard`] holds it open), and the flute's kill leaves
    /// the ally standing at 0 HP. On by default; off under
    /// [`Self::pin_retail`].
    pub enemy_item_cursor_fix: bool,
    /// Jewel fix (the engine twin of the patcher's `--jewel-fix`): the boss
    /// cinematic casts that retail rolls through the resist-bypass wrapper
    /// `FUN_801DD6B4` roll through the respecting one, `FUN_801DD4B0`, so
    /// elemental jewels, guards and All Guard apply to them like every other
    /// special. Off by default (it is a balance change) and under
    /// [`Self::pin_retail`].
    pub jewel_fix: bool,
    /// Battle HP-readout guard (port softlock fix, **on** by default): a
    /// party slot whose displayed HP differs from its resting value (live HP
    /// less the melee combo total still banked, which the readout runs ahead
    /// of mid-combo) with nothing left in the readout's pending accumulator - the absorbing state that
    /// parks the action SM's state `0x51` on every party-targeted action
    /// (`docs/subsystems/battle-action-exit-gates.md`) - gets the difference
    /// re-seeded, so the readout counts to live HP and the gate opens. Retail
    /// re-syncs only on a poison / regen tick (`FUN_801E752C`). The patcher
    /// has no counterpart. Off under [`Self::pin_retail`]; the invariant holds
    /// in every state retail itself produces cleanly, so the guard is an
    /// identity there.
    pub hp_readout_guard: bool,
    /// Heal numerals (enhancement, **off** by default, `--heal-numerals` opts
    /// in): a battle restore that retail lands with no numeral - an item's
    /// HP / MP / revive arm of `FUN_800402F4`, the Life Grail tick, the Lost
    /// Grail's Final Heal, the AI companion's heal and a catalog heal cast -
    /// throws a heal-coloured number over its patient. Retail pushes none of
    /// them onto the damage-number ring, so off (the default, and always
    /// under [`Self::pin_retail`]) only the HP figure rolls up. Presentation
    /// only: no HP, readout or RNG change.
    pub heal_numerals: bool,
    /// Stoned-seat rescale (a fix of a retail oversight, **on** by default):
    /// Iota's exit (PROT 0921 arm `0xB`) stands every row seat back at unity
    /// render scale. Retail's restore stores the saved trio, facing, radius
    /// `+0x58` and size byte but no scale `+0x72`, so a Stoned monster, which
    /// arm 9 shrank and the hit loop skips, keeps the shrunken scale and
    /// stays drawn at a sliver of its size. Off (and under
    /// [`Self::pin_retail`]) the seat keeps retail's scale.
    pub stone_scale_fix: bool,
    /// Bio Castle approach (an enhancement, **on** by default): on `map01`
    /// after Rim Elm fuses into the castle (flag `0x3BA`), pressing into the
    /// castle's painted body from any side crosses its door, as walking onto
    /// the door tile `(95, 23)` does. Retail opens that door from the west
    /// only - the tile is the castle's north-west corner - so a party arriving
    /// from the south or the east stands against a wall with no way in. The
    /// cue engages the same `P2[37]` portal, so the arrival, flags and Door
    /// of Wind seat are retail's; the collision grid is untouched, so the
    /// castle stays solid. Off (and under [`Self::pin_retail`]) only the door
    /// tile enters. See `World::bio_castle_approach_cue`.
    pub bio_castle_approach: bool,
    /// Spirit AP (the engine twin of the patcher's `--spirit-ap`): the AP a
    /// Spirit turn charges into the gauge, retail [`SPIRIT_AP_RETAIL`]
    /// (`actor[+0x224] = 0x20` at `0x801E5D84`). Negative drains the gauge,
    /// floored at zero, with the two AP-Boost bonuses inert, as the patch
    /// rewrites it. Held to [`SPIRIT_AP_RANGE`]; retail under
    /// [`Self::pin_retail`].
    pub spirit_ap: i16,
    /// Enemy-damage AP (the engine twin of `--damage-ap`): the AP a defender
    /// gains per 100% of max HP a hit takes, retail [`DAMAGE_AP_RETAIL`].
    /// Negative drains, with the bonuses inert. Held to [`DAMAGE_AP_RANGE`];
    /// retail under [`Self::pin_retail`].
    pub damage_ap: i16,
    /// Seru catch rate (the engine twin of `--seru-catch-rate`): one flat
    /// percent in place of every capturable monster's own catch chance.
    /// `None` (retail, and under [`Self::pin_retail`]) reads each record's.
    pub seru_catch_pct: Option<u8>,
    /// Enemy attack count, in permille (the engine twin of
    /// `--enemy-attack-count`): each affordable attack entry's AGL price is
    /// divided by it ([`scale_attack_cost`]). `1000` is retail.
    pub enemy_attack_permille: u16,
    /// Enemy stat scale, in permille (the engine twin of a uniform
    /// `--enemy-stat-scale`): every monster's HP / MP / ATK / UDF / LDF / INT /
    /// SPD record value is scaled before the battle loader's boost
    /// ([`scale_stat_permille`]). `1000` is retail.
    pub enemy_stat_permille: u16,
    /// What the host's options multiplied a run by before the run had one
    /// value for each setting, for the saves of that time: a loaded save
    /// without the settled mark takes them in
    /// (`World::run_rules_load_block`). `None` on a host that never set any.
    pub carried_values: Option<legaia_engine_run_rules::values::RunValues>,
    /// The retail mode holds [`Self::carried_values`] off, as it held the
    /// options themselves. A run loaded meanwhile is saved unmarked, so a
    /// later session still takes them in.
    pub carried_held: bool,
    /// Bonus equipment drop (the engine twin of `--equipment-drops`): once
    /// per won battle, after the normal drop, a [`BONUS_DROP_CHANCE_PCT`]
    /// roll grants one random piece of equipment. Off by default and under
    /// [`Self::pin_retail`].
    pub bonus_drop: bool,
    /// Save anywhere: the pause menu's Save row is enabled in every scene
    /// the menu opens in, not only where the scene's MAN permits it (retail:
    /// the three kingdom world maps) or a save point opens the screen. Not
    /// retail; off by default and under [`Self::pin_retail`].
    pub save_anywhere: bool,
    /// Open a fight's prompt off the seat axis (port judgement, **on** by
    /// default): the battle camera's idle orbit starts on the field camera's
    /// azimuth, moved out of the window where the two rows overlap. The
    /// entry sweep and the name hold still run on yaw `0`, which frames the
    /// enemy party; the hand-over to the far framing swings out
    /// (`legaia_engine_battle_vm::battle_cam_script::battle_entry_yaw`).
    /// Retail's battle init zeroes the yaw word (`0x80055E84`) and every
    /// fight opens looking down the seat axis, then orbits out of it -
    /// what both PCSX-Redux openings read (`gaza2_card_battle_init`,
    /// `cort_evolved_card_battle_init`: yaw `0` under the entry sweep). Off
    /// under [`Self::pin_retail`].
    pub battle_entry_off_axis: bool,
    /// Centre a Super or Miracle finisher's name label on its own width (port
    /// judgement, **on** by default). Retail measures one fixed string
    /// (`0x80076024`, "Vulture Blade") ahead of the arts-table walk
    /// (`0x8004BBB8..0x8004BBE4`), and the walk (`FUN_8004C650`) re-measures
    /// only a name the table holds, so a finisher's label keeps that string's
    /// pen. Off under [`Self::pin_retail`].
    pub centre_finisher_label: bool,
    /// Action movement (enhancement, **off** by default): the field player
    /// runs on the platformer controller of
    /// [`legaia_engine_field::action_movement`] (momentum, sprint, jump and
    /// double jump, dash, coyote time, gravity onto the scene's floor
    /// levels) in place of the retail walk and its settle, whenever the walk
    /// would have run: every pad lock still holds. Jump is
    /// [`crate::world::ACTION_JUMP_BUTTON`], dash
    /// [`crate::world::ACTION_DASH_BUTTON`]. Off under [`Self::pin_retail`];
    /// off, the walk is untouched.
    pub action_movement: bool,
    /// The "Unlock Travel" cheat (`PlayerCheat::UnlockTravel`): the
    /// expansion Journal's Travel page lists every map of the active pack,
    /// not only the ones the party has entered
    /// (`legaia_engine_expansion::journal::visited_flag`). Off by default;
    /// pack-only, so not a fidelity toggle and untouched by
    /// [`Self::pin_retail`].
    pub travel_all_maps: bool,
    /// The options screen's nine config words as the host last pushed them
    /// (`crate::options::apply_to_world`) or a save last loaded them. The
    /// rows the simulation reads have their own mirrors here and on
    /// `FieldLocomotion::run_default`; this keeps the rest (Sound, the
    /// vibration rows) so a save carries the whole window, as retail's
    /// does. See `WorldSaveState::retail_options` (`legaia-engine-save-state`).
    pub retail_options: legaia_save::card::RetailOptions,
    /// The option words a save load restored that the host has not adopted
    /// yet (`WorldSaveState::take_loaded_options` (`legaia-engine-save-state`)).
    pub loaded_options: Option<legaia_save::card::RetailOptions>,
}

/// The default of [`WorldToggles::battle_sm_frame_cadence`] - the one value
/// every host starts from: [`WorldToggles::new`], the native session's
/// environment switch (`legaia_engine_session::native::apply_env_world_toggles`,
/// which raises or lowers from here) and the browser play page's
/// `PageToggles` with its "Original battle speed" box, which reads the runtime
/// before its first write.
pub const DEFAULT_BATTLE_SM_FRAME_CADENCE: bool = true;

/// The field CD timing a play host seats ([`WorldToggles::field_cd_timing`]):
/// a console's, whose clip stop watch takes `.065` of the CPU, so a voiced
/// cutscene runs at a console's pace rather than PCSX-Redux's slower one.
pub const PLAY_FIELD_CD_TIMING: legaia_engine_battle_loop::frame_clock::CdTiming =
    legaia_engine_battle_loop::frame_clock::CdTiming::Console;

/// The battle CD timing a play host seats ([`WorldToggles::battle_cd_timing`]):
/// a console's, so a voiced arm, an item's or Spirit's line and an arts shout
/// run at a console's pace rather than PCSX-Redux's slower one.
pub const PLAY_BATTLE_CD_TIMING: legaia_engine_battle_loop::frame_clock::CdTiming =
    legaia_engine_battle_loop::frame_clock::CdTiming::Console;

/// The CD timing a player's session runs on, field and battle
/// ([`play_cd_timing`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayCdTiming {
    /// [`WorldToggles::field_cd_timing`].
    pub field: legaia_engine_battle_loop::frame_clock::CdTiming,
    /// [`WorldToggles::battle_cd_timing`].
    pub battle: legaia_engine_battle_loop::frame_clock::CdTiming,
}

impl PlayCdTiming {
    /// Seat both timings on `toggles`.
    pub fn apply(self, toggles: &mut WorldToggles) {
        toggles.field_cd_timing = self.field;
        toggles.battle_cd_timing = self.battle;
    }
}

/// The CD timing a player's session runs on: [`PLAY_FIELD_CD_TIMING`] and
/// [`PLAY_BATTLE_CD_TIMING`], a console's both. Both play hosts start from
/// it (the native window through `legaia_engine_session::native::play_cd_timing`,
/// which takes the environment's overrides; the play page through
/// `apply_page_toggles`, which takes its PCSX-Redux pacing boxes), and so does
/// any harness that plays what a player plays. The engine's own default,
/// which every comparison child keeps, is PCSX-Redux's.
pub const fn play_cd_timing() -> PlayCdTiming {
    PlayCdTiming {
        field: PLAY_FIELD_CD_TIMING,
        battle: PLAY_BATTLE_CD_TIMING,
    }
}

/// [`WorldToggles::exp_rate_permille`] at retail: every reward as authored.
pub const EXP_RATE_RETAIL: u16 = 1000;

/// The range [`WorldToggles::exp_rate_permille`] is held to: `0.1x..=5x`, the
/// patcher's `--exp-scale` range.
pub const EXP_RATE_RANGE: std::ops::RangeInclusive<u16> = 100..=5000;

/// [`WorldToggles::gold_rate_permille`] at retail: every reward as authored.
pub const GOLD_RATE_RETAIL: u16 = 1000;

/// The range [`WorldToggles::gold_rate_permille`] is held to: `0.1x..=5x`, the
/// patcher's `--gold-scale` range.
pub const GOLD_RATE_RANGE: std::ops::RangeInclusive<u16> = 100..=5000;

/// The share of a fled formation's EXP [`WorldToggles::flee_exp`] banks, in
/// percent: the patcher's `--flee-exp-pct` default.
pub const FLEE_EXP_PCT: u32 = 5;

/// The scenes [`WorldToggles::fortress_encounter_fix`] applies in: Jette's
/// Absolute Fortress, entrance and interior - the only scenes outside the
/// Floating Castle whose encounter condition list names
/// [`FORTRESS_STALE_FLAG`] (`docs/reference/glitches/field-oddities.md`).
pub const FORTRESS_ENCOUNTER_SCENES: [&str; 2] = ["deroa", "chitei2"];

/// The Floating Castle's last-minute "no battles" system flag, which the
/// escape-success record never lowers.
pub const FORTRESS_STALE_FLAG: u16 = 0x15;

/// The scene [`WorldToggles::tetsu_spar_fix`] applies in: Rim Elm before the
/// Mist, the one scene whose scripts name [`TETSU_SPAR_COUNTED_FLAG`].
pub const TETSU_SPAR_SCENE: &str = "town01";
/// Tetsu's spar was fought: `town01` `P1[10]` raises it as his third answer
/// starts the fight (`52 0B` at `+0x76A`).
pub const TETSU_SPAR_FOUGHT_FLAG: u16 = 0x20B;
/// The measuring at Vahn's house is done: `town01` `P2[5]` raises it first.
pub const TETSU_MEASURED_FLAG: u16 = 0x227;
/// The spar counts towards the hunters' return: the spar's return raises it
/// only while [`TETSU_MEASURED_FLAG`] is up (`72 27 05 00` / `26 04 00` /
/// `52 0C` at `P1[10]` `+0x7FB`), and Tetsu's "Nothing in particular" spawns
/// the return (`P2[6]`) on it (`72 0C 1B 01` at `+0xA43`).
pub const TETSU_SPAR_COUNTED_FLAG: u16 = 0x20C;

/// [`WorldToggles::spirit_ap`] at retail (`0x20`).
pub const SPIRIT_AP_RETAIL: i16 = legaia_engine_battle_vm::battle_action::SPIRIT_AP_RETAIL;
/// The patcher's `--spirit-ap` range.
pub const SPIRIT_AP_RANGE: std::ops::RangeInclusive<i16> = -100..=100;
/// [`WorldToggles::damage_ap`] at retail: a full-HP hit fills the gauge.
pub const DAMAGE_AP_RETAIL: i16 = legaia_engine_battle_vm::battle_formulas::DAMAGE_AP_RETAIL;
/// The patcher's `--damage-ap` range.
pub const DAMAGE_AP_RANGE: std::ops::RangeInclusive<i16> = -200..=200;
/// A permille scale at retail: the identity.
pub const SCALE_RETAIL: u16 = 1000;
/// The range the permille sliders are held to: `0.1x..=5x`, the patcher's
/// `ScalePermille` range.
pub const SCALE_RANGE: std::ops::RangeInclusive<u16> = 100..=5000;
/// The bonus equipment drop's per-battle chance, in percent: the patcher's
/// `--equipment-drop-chance` default.
pub const BONUS_DROP_CHANCE_PCT: u32 = 5;
/// The monster the enemy sliders never touch: Tetsu, the Rim Elm sparring
/// partner (unwinnable by design), as the patcher's
/// `SCALE_PINNED_MONSTER_IDS` pins him.
pub const SCALE_PINNED_MONSTER_ID: u16 = 79;

/// Scale one monster stat by `permille` with the patcher's `scale_stats`
/// rule: round half up, a zero stays zero, a non-zero clamps to
/// `1..=u16::MAX`. `1000` is the identity.
pub fn scale_stat_permille(v: u16, permille: u16) -> u16 {
    if v == 0 || permille == SCALE_RETAIL {
        return v;
    }
    let scaled = (u32::from(v) * u32::from(permille) + 500) / 1000;
    scaled.clamp(1, u32::from(u16::MAX)) as u16
}

/// Scale one attack entry's AGL price by an attack-count multiplier with the
/// patcher's `attack_count::scale_cost` rule: the `0xFF` sentinel, a zero
/// cost and a retail-unaffordable cost (`> agl`) are left alone; otherwise
/// `round-half-up(cost * 1000 / permille)` clamped to `1..=min(agl, 0xFE)`,
/// so a retail attacker keeps at least one strike a turn.
pub fn scale_attack_cost(cost: u8, agl: u16, permille: u16) -> u8 {
    if permille == SCALE_RETAIL || cost == 0xFF || cost == 0 || u16::from(cost) > agl {
        return cost;
    }
    let p = u32::from(permille);
    let scaled = (u32::from(cost) * 1000 + p / 2) / p;
    let cap = u32::from(agl.min(0xFE));
    scaled.clamp(1, cap) as u8
}

/// Scale one monster's base EXP reward by `permille`, with the patcher's
/// `--exp-scale` arithmetic (`legaia_patcher::rewards::scale_exp_value`):
/// round half up, a zero reward stays zero, a non-zero one clamps to
/// `1..=u16::MAX`. `1000` is exactly the identity.
pub fn scale_exp_permille(exp: u16, permille: u16) -> u16 {
    if exp == 0 || permille == EXP_RATE_RETAIL {
        return exp;
    }
    let scaled = (u32::from(exp) * u32::from(permille) + 500) / 1000;
    scaled.clamp(1, u32::from(u16::MAX)) as u16
}

/// Scale one monster's base gold reward by `permille`, with the patcher's
/// `--gold-scale` arithmetic (`legaia_patcher::rewards::scale_gold_value`):
/// the EXP rule ([`scale_exp_permille`]) on the record's gold halfword.
/// `1000` is exactly the identity.
pub fn scale_gold_permille(gold: u16, permille: u16) -> u16 {
    scale_exp_permille(gold, permille)
}

impl WorldToggles {
    pub fn new() -> Self {
        Self {
            region_rules: RegionRules::default(),
            pal_50hz: false,
            oe_ligature: false,
            entry_pulse_enabled: true,
            reduce_flashing: true,
            draw_dither: true,
            view_window_crop: true,
            volumetric_fog: false,
            live_gameplay_loop: false,
            smarter_monster_targeting: false,
            use_vm_dialogue: false,
            use_damage_finish: true,
            select_attack: legaia_engine_system::option_values::SelectAttackOpt::default(),
            battle_command: legaia_engine_system::option_values::BattleCommandOpt::default(),
            battle_camera: legaia_engine_system::option_values::BattleCameraOpt::default(),
            field_hp_display: legaia_engine_system::option_values::HpDisplayOpt::Immediate,
            overworld_marker_overlay: false,
            battle_pass_rand_draw: true,
            battle_sm_frame_cadence: DEFAULT_BATTLE_SM_FRAME_CADENCE,
            battle_party_cost_step: true,
            battle_gpu_cost_step: false,
            gpu_cost_timing: legaia_engine_system::gpu_draw_cost::GpuTiming::DuckStation,
            battle_walker_census_frame: false,
            battle_burst_spawn_order: true,
            battle_console_frame_cost: true,
            battle_console_twin_cost: false,
            battle_summon_opening_census: true,
            battle_gpu_census_bodies: true,
            field_console_frame_cost: true,
            field_gpu_cost_step: false,
            battle_me_decode_cost: true,
            battle_arts_shout_cd: false,
            battle_module_line_ratio_milli:
                legaia_engine_battle_loop::frame_clock::XA_POLL_WORK_RATIO_MILLI,
            battle_polled_leaf_cost: false,
            battle_effect_walk_cost: false,
            derived_frame_cost: true,
            battle_derived_frame_cost: false,
            battle_grounded_frame_cost: false,
            battle_sideband_sector_cost: true,
            battle_score_blank_cost: true,
            battle_score_opening_blank: true,
            battle_selector_seek_cost: true,
            battle_level_change_cost: true,
            battle_pcsx_cast_drive: true,
            battle_census_retail_culls: true,
            battle_floor_walk_whole: true,
            battle_leaf_shatter: true,
            battle_leaf_party: true,
            battle_leaf_grid_walk: true,
            battle_leaf_trail_sweep: true,
            battle_arts_shout_window: true,
            battle_arts_shout_ratio_milli:
                legaia_engine_battle_loop::frame_clock::ARTS_SHOUT_CENSUS_RATIO_MILLI,
            battle_leaf_walker: true,
            battle_leaf_bank2: false,
            battle_leaf_paths: false,
            battle_summon_own_cost: true,
            battle_arm_step_floor: true,
            battle_funnel_clip_seek: true,
            battle_clip_frame_cost: true,
            battle_capture_band_cost: true,
            battle_summon_band_cost: true,
            battle_summon_band_console: false,
            battle_leaf_hud: false,
            battle_leaf_part_walk: false,
            battle_leaf_builds: true,
            battle_escape_exit_table: true,
            battle_leaf_regrounded: false,
            battle_far_arm_parts: true,
            battle_cd_timing: legaia_engine_battle_loop::frame_clock::CdTiming::PcsxRedux,
            battle_frame_span_law: true,
            battle_poly_frame_cost: true,
            battle_surface_frame_cost: true,
            battle_opening_frame_cost: true,
            battle_opening_rand_order: true,
            field_battle_prestage: true,
            battle_idle_commit_first_keyframe: true,
            battle_sideband_turn_passes: true,
            field_frame_cost: true,
            field_frame_span_law: true,
            field_cd_timing: legaia_engine_battle_loop::frame_clock::CdTiming::PcsxRedux,
            field_cost_placed_walk: true,
            field_cost_own_draw: true,
            field_cost_frame_view: true,
            field_vram_carry: true,
            field_cost_prim_outcomes: true,
            field_cost_exact_paths: true,
            field_cost_overworld_paths: true,
            field_cost_tick_paths: true,
            field_cost_hud: true,
            field_cost_box: true,
            field_cost_crawl: true,
            field_cost_score_opening: true,
            field_cost_cd_sectors: true,
            field_cost_score_events: true,
            field_cost_clones: true,
            field_cost_shatter: true,
            field_cost_tint_bank: true,
            field_cost_placed_outcomes: true,
            field_cost_actor_outcomes: true,
            field_cost_object_paths: true,
            field_cost_ripple: true,
            field_cost_scroll_fire: true,
            field_cost_bgm_reattach: true,
            field_cost_clut_fades: true,
            field_cost_clut_fade_arm: true,
            pager_frame_phase: true,
            field_cost_irq_count: true,
            field_cost_vsync_return: true,
            field_cost_clip_quads: true,
            field_cost_score_notes: true,
            field_cost_score_fade: true,
            field_cost_sprite_near: true,
            program_parts: true,
            field_cost_default_arm_paths: true,
            part_teardown_walk: true,
            field_cost_sprite_vm: true,
            field_cost_default_arm_vm: true,
            field_cost_static_arm_paths: true,
            field_cost_placed_live: true,
            field_cost_clut_walk: true,
            field_cost_plain_part_vm: true,
            field_cost_picker: true,
            field_cost_score_flush_voices: true,
            field_cost_other_measured: true,
            field_cost_recompiler_core: true,
            field_cost_counted_paths: true,
            field_cost_wall_from_return: true,
            world_map_frame_cost: true,
            fishing_frame_cost: true,
            battle_poly_window_count: false,
            arts_saved_list: false,
            hop_landing_guard: true,
            slot_quick_collect: true,
            skip_load_holds: true,
            immediate_pad: true,
            smooth_walk: true,
            smooth_map_display: true,
            smooth_camera: true,
            smooth_actors: true,
            shiny_seru: true,
            battle_memo_verify: false,
            flee_exp: false,
            exp_rate_permille: EXP_RATE_RETAIL,
            gold_rate_permille: GOLD_RATE_RETAIL,
            fortress_encounter_fix: true,
            tetsu_spar_fix: true,
            enemy_item_cursor_fix: true,
            jewel_fix: false,
            hp_readout_guard: true,
            heal_numerals: false,
            stone_scale_fix: true,
            bio_castle_approach: true,
            spirit_ap: SPIRIT_AP_RETAIL,
            damage_ap: DAMAGE_AP_RETAIL,
            seru_catch_pct: None,
            enemy_attack_permille: SCALE_RETAIL,
            enemy_stat_permille: SCALE_RETAIL,
            carried_values: None,
            carried_held: false,
            bonus_drop: false,
            save_anywhere: false,
            battle_entry_off_axis: true,
            centre_finisher_label: true,
            action_movement: false,
            travel_all_maps: false,
            retail_options: legaia_save::card::RetailOptions::default(),
            loaded_options: None,
        }
    }
}

impl WorldToggles {
    /// Whether a census-priced battle frame waits out the table the GPU
    /// draws: on Mednafen's timing, with the frame on its clock
    /// ([`Self::battle_console_frame_cost`]). A console waits it out too, but
    /// pricing the drawn table keeps a CPU copy of every mesh, so the play
    /// hosts leave it to [`Self::battle_gpu_cost_step`].
    pub fn battle_mednafen_gpu_wait(&self) -> bool {
        self.battle_console_frame_cost && self.battle_cd_timing == super::CdTiming::Mednafen
    }

    /// Whether a field frame is priced on a console's CPU and waits out a
    /// console's GPU ([`Self::field_console_frame_cost`]).
    pub fn field_console_clock(&self) -> bool {
        self.field_console_frame_cost && self.field_cd_timing != super::CdTiming::PcsxRedux
    }

    /// Pin every fidelity toggle to retail's behaviour: no entry pulse, no
    /// photosensitivity slew, the retail tile crop, no volumetric fog, the
    /// uniform monster target, the damage finisher and the battle pass's
    /// discarded draw, the CD-wait holds, the frame-latched pad, the
    /// once-a-frame walk and map display, and every gameplay tweak and battle
    /// tuning at retail. The loop and dialogue-routing switches, the
    /// frame-cost measurement switches and the option mirrors are host
    /// wiring, not fidelity, and are left alone.
    ///
    /// A bare [`WorldToggles::new`] is not this: it keeps the
    /// photosensitivity slew, the entry pulse and the other default-on
    /// enhancements and fixes on, so a host that never plumbs options is safe
    /// by default. A headless comparison against retail calls this.
    pub fn pin_retail(&mut self) {
        self.entry_pulse_enabled = false;
        self.reduce_flashing = false;
        self.view_window_crop = true;
        self.volumetric_fog = false;
        self.smarter_monster_targeting = false;
        self.use_damage_finish = true;
        self.overworld_marker_overlay = false;
        self.battle_pass_rand_draw = true;
        self.hop_landing_guard = false;
        self.slot_quick_collect = false;
        self.skip_load_holds = false;
        self.immediate_pad = false;
        self.smooth_walk = false;
        self.smooth_map_display = false;
        self.smooth_camera = false;
        self.smooth_actors = false;
        self.arts_saved_list = false;
        self.shiny_seru = false;
        self.flee_exp = false;
        self.exp_rate_permille = EXP_RATE_RETAIL;
        self.gold_rate_permille = GOLD_RATE_RETAIL;
        self.fortress_encounter_fix = false;
        self.tetsu_spar_fix = false;
        self.enemy_item_cursor_fix = false;
        self.jewel_fix = false;
        self.hp_readout_guard = false;
        self.heal_numerals = false;
        self.stone_scale_fix = false;
        self.bio_castle_approach = false;
        self.spirit_ap = SPIRIT_AP_RETAIL;
        self.damage_ap = DAMAGE_AP_RETAIL;
        self.seru_catch_pct = None;
        self.enemy_attack_permille = SCALE_RETAIL;
        self.enemy_stat_permille = SCALE_RETAIL;
        self.carried_held = true;
        self.bonus_drop = false;
        self.save_anywhere = false;
        self.battle_entry_off_axis = false;
        self.centre_finisher_label = false;
        self.action_movement = false;
    }

    /// The fidelity toggles currently off their retail value, by field name.
    /// Empty after [`Self::pin_retail`].
    pub fn retail_deviations(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.entry_pulse_enabled {
            out.push("entry_pulse_enabled");
        }
        if self.reduce_flashing {
            out.push("reduce_flashing");
        }
        if !self.view_window_crop {
            out.push("view_window_crop");
        }
        if self.volumetric_fog {
            out.push("volumetric_fog");
        }
        if self.smarter_monster_targeting {
            out.push("smarter_monster_targeting");
        }
        if !self.use_damage_finish {
            out.push("use_damage_finish");
        }
        if self.overworld_marker_overlay {
            out.push("overworld_marker_overlay");
        }
        if !self.battle_pass_rand_draw {
            out.push("battle_pass_rand_draw");
        }
        if self.hop_landing_guard {
            out.push("hop_landing_guard");
        }
        if self.slot_quick_collect {
            out.push("slot_quick_collect");
        }
        if self.skip_load_holds {
            out.push("skip_load_holds");
        }
        if self.immediate_pad {
            out.push("immediate_pad");
        }
        if self.smooth_walk {
            out.push("smooth_walk");
        }
        if self.smooth_map_display {
            out.push("smooth_map_display");
        }
        if self.smooth_camera {
            out.push("smooth_camera");
        }
        if self.smooth_actors {
            out.push("smooth_actors");
        }
        if self.arts_saved_list {
            out.push("arts_saved_list");
        }
        if self.shiny_seru {
            out.push("shiny_seru");
        }
        if self.flee_exp {
            out.push("flee_exp");
        }
        if self.exp_rate_permille != EXP_RATE_RETAIL {
            out.push("exp_rate_permille");
        }
        if self.gold_rate_permille != GOLD_RATE_RETAIL {
            out.push("gold_rate_permille");
        }
        if self.fortress_encounter_fix {
            out.push("fortress_encounter_fix");
        }
        if self.tetsu_spar_fix {
            out.push("tetsu_spar_fix");
        }
        if self.enemy_item_cursor_fix {
            out.push("enemy_item_cursor_fix");
        }
        if self.jewel_fix {
            out.push("jewel_fix");
        }
        if self.hp_readout_guard {
            out.push("hp_readout_guard");
        }
        if self.heal_numerals {
            out.push("heal_numerals");
        }
        if self.stone_scale_fix {
            out.push("stone_scale_fix");
        }
        if self.bio_castle_approach {
            out.push("bio_castle_approach");
        }
        if self.spirit_ap != SPIRIT_AP_RETAIL {
            out.push("spirit_ap");
        }
        if self.damage_ap != DAMAGE_AP_RETAIL {
            out.push("damage_ap");
        }
        if self.seru_catch_pct.is_some() {
            out.push("seru_catch_pct");
        }
        if self.enemy_attack_permille != SCALE_RETAIL {
            out.push("enemy_attack_permille");
        }
        if self.enemy_stat_permille != SCALE_RETAIL {
            out.push("enemy_stat_permille");
        }
        if self.bonus_drop {
            out.push("bonus_drop");
        }
        if self.save_anywhere {
            out.push("save_anywhere");
        }
        if self.battle_entry_off_axis {
            out.push("battle_entry_off_axis");
        }
        if self.centre_finisher_label {
            out.push("centre_finisher_label");
        }
        if self.action_movement {
            out.push("action_movement");
        }
        out
    }
}

impl Default for WorldToggles {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod fidelity_tests {
    use super::WorldToggles;

    /// The engine's default is the recordings' machine, which every harness
    /// keeps; the players' is a console's, field and battle, and seating it
    /// writes both and nothing else.
    #[test]
    fn players_run_a_consoles_cd_timing_and_harnesses_pcsx_redux() {
        use legaia_engine_battle_loop::frame_clock::CdTiming;
        let base = WorldToggles::new();
        assert_eq!(base.field_cd_timing, CdTiming::PcsxRedux);
        assert_eq!(base.battle_cd_timing, CdTiming::PcsxRedux);
        let play = super::play_cd_timing();
        assert_eq!(
            (play.field, play.battle),
            (CdTiming::Console, CdTiming::Console)
        );
        let mut t = WorldToggles::new();
        play.apply(&mut t);
        assert_eq!(t.field_cd_timing, CdTiming::Console);
        assert_eq!(t.battle_cd_timing, CdTiming::Console);
        t.field_cd_timing = base.field_cd_timing;
        t.battle_cd_timing = base.battle_cd_timing;
        assert_eq!(t.retail_deviations(), base.retail_deviations());
    }

    #[test]
    fn pinned_toggles_report_no_deviation() {
        let mut t = WorldToggles::new();
        // The bare default keeps three safety / enhancement toggles, the
        // load-hold skip, the shiny roll, the Fortress fix and the off-axis
        // battle open on.
        assert_eq!(
            t.retail_deviations(),
            [
                "entry_pulse_enabled",
                "reduce_flashing",
                "hop_landing_guard",
                "slot_quick_collect",
                "skip_load_holds",
                "immediate_pad",
                "smooth_walk",
                "smooth_map_display",
                "smooth_camera",
                "smooth_actors",
                "shiny_seru",
                "fortress_encounter_fix",
                "tetsu_spar_fix",
                "enemy_item_cursor_fix",
                "hp_readout_guard",
                "stone_scale_fix",
                "bio_castle_approach",
                "battle_entry_off_axis",
                "centre_finisher_label"
            ]
        );
        t.pin_retail();
        assert!(t.retail_deviations().is_empty());
    }

    #[test]
    fn every_deviation_is_one_pin_undoes() {
        let mut t = WorldToggles::new();
        t.view_window_crop = false;
        t.volumetric_fog = true;
        t.smarter_monster_targeting = true;
        t.use_damage_finish = false;
        t.overworld_marker_overlay = true;
        t.battle_pass_rand_draw = false;
        t.arts_saved_list = true;
        t.flee_exp = true;
        t.exp_rate_permille = 2000;
        t.gold_rate_permille = 2000;
        t.jewel_fix = true;
        t.heal_numerals = true;
        t.spirit_ap = 64;
        t.damage_ap = -50;
        t.seru_catch_pct = Some(100);
        t.enemy_attack_permille = 2000;
        t.enemy_stat_permille = 1500;
        t.bonus_drop = true;
        t.save_anywhere = true;
        t.action_movement = true;
        assert_eq!(t.retail_deviations().len(), 39);
        t.pin_retail();
        assert!(t.retail_deviations().is_empty());
    }

    /// The engine reads no process environment for a gameplay switch: a
    /// fresh set of toggles is the same whatever the environment holds, so
    /// a host with no environment (the browser) starts where a native one
    /// does and raises a switch only by writing the field.
    #[test]
    fn env_switches_default_off_in_the_engine() {
        let t = WorldToggles::new();
        assert_eq!(
            t.battle_sm_frame_cadence,
            super::DEFAULT_BATTLE_SM_FRAME_CADENCE
        );
        assert!(!t.arts_saved_list);
    }

    #[test]
    fn exp_scale_matches_the_patcher_arithmetic() {
        use super::scale_exp_permille as s;
        assert_eq!(s(37, 1000), 37);
        assert_eq!(s(0, 3000), 0);
        assert_eq!(s(1, 100), 1); // never scaled away
        assert_eq!(s(15, 1500), 23); // 22.5 rounds half up
        assert_eq!(s(u16::MAX, 5000), u16::MAX);
        use super::scale_gold_permille as g;
        assert_eq!(g(120, 1000), 120);
        assert_eq!(g(0, 5000), 0);
        assert_eq!(g(3, 1500), 5); // 4.5 rounds half up
        assert_eq!(g(u16::MAX, 2000), u16::MAX);
    }

    #[test]
    fn enemy_scales_match_the_patcher_arithmetic() {
        use super::{scale_attack_cost as c, scale_stat_permille as st};
        assert_eq!(st(250, 1000), 250);
        assert_eq!(st(0, 2000), 0);
        assert_eq!(st(5, 100), 1);
        assert_eq!(st(15, 1500), 23);
        // Two-hit enemy at 2x -> four hits: the price halves.
        assert_eq!(c(44, 88, 2000), 22);
        // Below 1x the price never passes the AGL: one strike minimum.
        assert_eq!(c(88, 88, 500), 88);
        assert_eq!(c(0xFF, 88, 2000), 0xFF);
        assert_eq!(c(200, 99, 2000), 200, "retail lockouts stay locked");
        assert_eq!(c(0, 88, 2000), 0);
    }
}

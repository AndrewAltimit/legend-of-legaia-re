# Engine: decided defaults

Part of [the engine reimplementation](../engine.md): the toggles whose default is a measured decision, each with its reason and where the evidence is.

Each row below is a `WorldToggles` field whose default was chosen against the film sets, the stills or the cutscene films. Retail behaviour does not settle these defaults. Most are frame-cost terms: a term can match retail's routine to the cycle and still be left off because the fitted price it would replace is closer to retail on more films.

The test `integration::decided_defaults` in `legaia-engine-core` (`crates/engine-core/tests/decided_defaults.rs`) reads this table and checks every row against `WorldToggles::new()`. A commit that changes one of these defaults fails that test, and the failure message names the row. To change a default deliberately, change the row in the same commit and give the new evidence in the *Why* cell or on the linked page.

The test also fails when a row names a field the test does not read, or when the test reads a field that has no row. A new decided default needs both the row and the field in the test's list.

The *Env* column is the native session's override (`legaia_engine_session::native::apply_env_world_toggles`): `1` raises the toggle and `0` lowers it. An override does not change the default. The play page has no setter for most of these toggles, so it always runs the default.

Every knob with its effect is in [the knobs pages](knobs.md). This page lists only the defaults that were decided by measurement.

## Battle frame cost

| Toggle | Env | Default | Why | Evidence |
|---|---|---|---|---|
| `battle_grounded_frame_cost` | `LEGAIA_BATTLE_GROUNDED_FRAME_COST` | off | Owner decision; do not re-ask. The table reads the interpreter's work within a hblank or two, but of `850` films `20` fall past `.01` (`127` rise), and the battle-end gate reads `25` rows under its baseline and `8` over. It also prices PCSX-Redux timing only, so a player's session, on a console's timing, does not change with it. | [Grounded table](../battle-stage-camera/frame-cost-grounded.md#grounded-table) |
| `battle_derived_frame_cost` | `LEGAIA_BATTLE_DERIVED_FRAME_COST` | off | It loses films that the fitted line holds (Cort's strike, Thunder Blast), and each set's mean reads within `.0013` of the line's. | [Derived pricing](../battle-stage-camera/frame-cost-census.md#derived-pricing) |
| `battle_leaf_regrounded` | `LEGAIA_BATTLE_LEAF_REGROUNDED` | off | Engine-wide it fails. Garmel's battle end takes retail's steps (`.980` to `.992`), but the ropeway's Done band and results hold sit on the step-`2` edge where retail's ring holds `3` (`.990` to `.942`). | [The regrounded price](../battle-stage-camera/frame-cost-fight-offset.md#the-regrounded-price) |
| `battle_leaf_hud` | `LEGAIA_BATTLE_LEAF_HUD` | off | It lifts the arts and enemy casts, but one strike film falls past `.01` and the strikes' mean does not rise. | [HUD packets](../battle-stage-camera/frame-cost-hud.md#hud-packets) |
| `battle_leaf_part_walk` | `LEGAIA_BATTLE_LEAF_PART_WALK` | off | Its `.3` hblanks a part is an arts fit. Held out, the strikes' offset reads `6.2` against `5.3` without it. It stays off together with the HUD term. | [List walk](../battle-stage-camera/frame-cost-hud.md#list-walk-over-the-live-parts) |
| `battle_leaf_bank2` | `LEGAIA_BATTLE_LEAF_BANK2` | off | Each per-path term lowers some films. The fitted line's largest misprice is the shadow, which neither term reaches. | [Body on bank 2](../battle-stage-camera/frame-cost-leaves.md#body-on-bank-2) |
| `battle_leaf_paths` | `LEGAIA_BATTLE_LEAF_PATHS` | off | The same as the bank-2 term, for every leaf: it lifts Garmel's battle ends and lowers about as many arts and enemy films, each at a step's edge. | [The gates with it on](../battle-stage-camera/frame-cost-case-notes.md#bank-2-and-per-path-terms) |
| `battle_polled_leaf_cost` | `LEGAIA_BATTLE_POLLED_LEAF` | off | Call Wave's arm 2 runs too long under it and the film falls past `.01`. It stays off until that line's end is fixed. | [Polled price of module lines](../battle-stage-camera/frame-cost-cd.md#polled-price-of-module-lines) |
| `battle_far_arm_parts` | `LEGAIA_BATTLE_FAR_ARM_PARTS` | off | Its one measured frame, Neo Star Slash's arm 6, prices close to the runner, but the film does not move because that module's arms are table-stepped. No film supports turning it on. | [Parts drawn by the far arm](../battle-stage-camera/frame-cost-cd.md#a-far-arm-part) |
| `battle_console_twin_cost` | `LEGAIA_BATTLE_CONSOLE_TWIN` | off | The default rescales the fitted price by the twin's ratio of the two clocks. The twin alone stays opt-in until a real console's frame ring is measured; on the Evil Medallion's cast it takes the Mednafen capture's correlation from `.796` to `.456`. On the play-clock films it raises five and lowers two (Rage and Hyper Elbow, by about `.03`). | [Pricing on the console table alone](../battle-stage-camera/frame-cost-console.md#pricing-on-the-console-table-alone) |
| `battle_leaf_builds` | `LEGAIA_BATTLE_LEAF_BUILDS` | on | With the weapon trail's sweep it lands Frost Breath's return on retail's step and lifts the arts and enemy casts' step agreement, and no film falls past `.01`. | [Ring builds](../battle-stage-camera/frame-cost-cd.md#ring-builds) |
| `battle_leaf_walker` | `LEGAIA_BATTLE_LEAF_WALKER` | on | It prices the walker's branches at retail's cycles. Two films are accepted trades: Nighto's Eye Beam and Ironman's Jagged Earth sit on its knife edges, and `=0` restores them. | [Walker cycles](../battle-stage-camera/frame-cost-leaves.md#walker-cycles) |
| `battle_summon_own_cost` | `LEGAIA_BATTLE_SUMMON_OWN_COST` | on | Summon arms priced by their own frames, only for the modules that work explains (`OWN_COST_SUMMONS`; on a console's clock the enemy casts of `OWN_COST_CAPTURES`), in place of steps read off one recording. | [Frame cost and load timing](knobs-frame-cost.md) |
| `battle_arm_step_floor` | `LEGAIA_BATTLE_ARM_STEP_FLOOR` | on | With more than one party seat up, a cast arm on a recorded step costs at least the work its frame draws. A lone caster's recording holds none of a full party's bodies. | [The floor](../battle-stage-camera/arm-step-table.md#floor-under-an-arms-step) |
| `battle_frame_span_law` | `LEGAIA_BATTLE_FRAME_SPAN` | on | Together with the census it raises all four film sets and drops no cue. A frame ends `FRAME_END_HBLANKS` (`6`) past its work. | [Census](../battle-stage-camera/frame-cost-census.md#census) |
| `battle_me_decode_cost` | `LEGAIA_BATTLE_ME_DECODE` | on | It carries the Super Arts' voiced commit passes and the win pose's commit pass over the step-`4` edge, as retail's do. | [Settled: battle timing](../../reference/re-settled-threads/battle/timing.md) |
| `battle_gpu_census_bodies` | `LEGAIA_BATTLE_GPU_CENSUS_BODIES` | on | The GPU wait is priced on the packets retail links, zero-area faces included. The play hosts never read it. | [The GPU wait](../battle-stage-camera/frame-cost-gpu.md#the-gpu-wait-on-the-censuss-packets) |
| `battle_opening_frame_cost` | none | on | A full party's opening runs retail's step `3` for about thirty passes after the load. The retail comparison's lead-in lowers it with the other pricing it keeps out of the replay. | [Battle-entry sweep](../battle-stage-camera/camera-framing.md#the-battle-entry-sweep) |
| `battle_escape_exit_table` | `LEGAIA_BATTLE_ESCAPE_EXIT_TABLE` | on | A granted flee's exit takes `200` vsyncs against retail's `195`; on the fitted line it took `213`. PCSX-Redux timing only. | [Fight offset](../battle-stage-camera/frame-cost-fight-offset.md) |
| `battle_opening_rand_order` | `LEGAIA_BATTLE_OPENING_RAND_ORDER` | on | The opening deals its `rand()` words to retail's sites. The retail comparison's lead-in keeps it on, because the seed pins are searched on that order. | [The opening's order](../battle-stage-camera/camera-opening.md#the-openings-rand-order) |
| `battle_sideband_turn_passes` | `LEGAIA_BATTLE_SIDEBAND_PASSES` | on | The side-band stage steps on battle passes and lands each slot on the drive's read time, where the old model used a count fitted at step `2`. | [Exit gates](../battle-action-exit-gates.md#the-side-band-stage-sets-the-bands-length) |
| `battle_idle_commit_first_keyframe` | `LEGAIA_BATTLE_IDLE_COMMIT_KEYFRAME` | on | The pass that commits an idle draws keyframe 0, as every other commit's pass does. | [Battle actor rendering](../battle-actor-rendering.md#the-commits-clip-tag-ladder) |
| `field_battle_prestage` | `LEGAIA_FIELD_BATTLE_PRESTAGE` | on | The party's battle files stream in the field on retail's CD clock. | [Cutscene timeline](../cutscene/timeline-port.md) |

## Field frame cost

| Toggle | Env | Default | Why | Evidence |
|---|---|---|---|---|
| `field_cost_other_measured` | `LEGAIA_FIELD_COST_OTHER_MEASURED` | off | Owner question open; do not re-ask. It lands `garmel`'s pre-Songi box on retail's press but moves `bubu2` `P2[2]`, `conc2` `P2[12]` and `uru` `P2[32]` off retail's steps. | [Derived model](derived-frame-cost.md) |
| `field_cost_sprite_paths` | `LEGAIA_FIELD_COST_SPRITE_PATHS` | off | A sprite part costs what retail's does, but the frames' other terms stand short: the story films' cameras go from `12866` vsyncs off to `13261`. | [Sprite parts](derived-frame-cost.md#sprite-parts-by-their-path) |
| `field_cost_motion_programs` | `LEGAIA_FIELD_COST_MOTION_PROGRAMS` | off | Nearer retail an actor, but `koin1b` `P2[5]` goes from `1` camera vsync off to `397`. | [What holds the switches off](derived-frame-cost.md#reasons-for-the-switches-that-are-off) |
| `field_cost_recompiler_core` | `LEGAIA_FIELD_COST_RECOMPILER_CORE` | off | The films' own core, but with it four `uru` and `town0b` films leave retail's steps at the `0x1FE` rung. | [What holds the switches off](derived-frame-cost.md#reasons-for-the-switches-that-are-off) |
| `field_cost_plain_part_vm` | `LEGAIA_FIELD_COST_PLAIN_PART_VM` | on | It prices the child that `uru`'s spawners seat on every other frame. With the models priced by their leaf paths no film leaves retail's steps for it, and `uru` `P2[30]` comes nearer. | [Derived model](derived-frame-cost.md) |
| `field_cost_overworld_paths` | `LEGAIA_FIELD_COST_OVERWORLD_PATHS` | on | A kingdom overworld's frame is priced by its own leaf bank and ground emitter, not at its states' means. | [Derived model](derived-frame-cost.md#a-kingdom-overworlds-frame) |
| `field_cost_default_arm_vm` | `LEGAIA_FIELD_COST_DEFAULT_ARM_VM` | on | It prices the parts' own passes, `3.6` hblanks of `uru`'s emitter beat. With the ticks around it priced by their paths it brings `bubu2`, `korb3` and `uru` nearer retail's steps. | [Derived model](derived-frame-cost.md) |
| `field_cost_box` | `LEGAIA_FIELD_COST_BOX` | on | On together with the actor outcomes, placed outcomes and object paths. Alone it moves no boxed film toward retail. | [Derived model](derived-frame-cost.md) |
| `field_cost_picker` | `LEGAIA_FIELD_COST_PICKER` | on | An option picker is a second framed window, `8` to `10` hblanks a frame that the box term left out. | [Derived model](derived-frame-cost.md) |
| `field_cost_actor_outcomes` | `LEGAIA_FIELD_COST_ACTOR_OUTCOMES` | on | Without the placed meshes' outcomes, `bubu2` `P2[2]` meets its `AD 17 08` a clip loop late. | [Derived model](derived-frame-cost.md) |
| `field_cost_placed_outcomes` | `LEGAIA_FIELD_COST_PLACED_OUTCOMES` | on | On together with the box term and the actor outcomes. Alone it sends `bubu2` `P2[2]` past an actor-flag window a loop late. | [Derived model](derived-frame-cost.md) |
| `field_cost_object_paths` | `LEGAIA_FIELD_COST_OBJECT_PATHS` | on | On together with the outcome terms. Alone it moves `bubu2` `P2[2]` from `0` to `+19`. | [Derived model](derived-frame-cost.md) |
| `field_cost_clones` | `LEGAIA_FIELD_COST_CLONES` | on | `kor5` `P2[3]`'s clone burst steps to `3` on retail's frame. | [Derived model](derived-frame-cost.md) |
| `field_cost_shatter` | `LEGAIA_FIELD_COST_SHATTER` | on | Without it a shattering body is priced about `120` hblanks short, and `noaru` `P2[31]` ran `95` vsyncs over its record's wait. | [Derived model](derived-frame-cost.md) |
| `field_cost_tint_bank` | `LEGAIA_FIELD_COST_TINT_BANK` | on | `bubu2` `P2[2]`'s last op lands on retail's vsync, and the frame-cost states' rungs are unchanged. | [Derived model](derived-frame-cost.md) |
| `field_cost_ripple` | `LEGAIA_FIELD_COST_RIPPLE` | on | `ropeway` `P2[31]`'s ripple frames land within `2..8` hblanks of retail's ring. On together with the pager phase and the cross-fades. | [Derived model](derived-frame-cost.md) |
| `field_cost_scroll_fire` | `LEGAIA_FIELD_COST_SCROLL_FIRE` | on | `tunnelc` `P2[14]`'s camera cut lands on a frame both scrollers fire and steps `3` with retail's; the frame-cost films' rungs and steps are unchanged. | [Derived model](derived-frame-cost.md#a-scrollers-tick) |
| `field_cost_clut_fades` | `LEGAIA_FIELD_COST_CLUT_FADES` | on | Each live `4C 61` fade's stepper is priced as retail runs it (twelve calls in `uru` `P2[34]`). | [One-off work](field-frame-cost.md#one-off-work-a-frames-tick-runs) |
| `field_cost_clut_fade_arm` | `LEGAIA_FIELD_COST_CLUT_FADE_ARM` | on | A fade's set-up call takes `uru` `P2[34]`'s arming frame past the `0x2D0` rung, as retail's does. | [Derived model](derived-frame-cost.md) |
| `field_cost_clut_walk` | `LEGAIA_FIELD_COST_CLUT_WALK` | on | The CLUT walkers' passes are priced as retail runs them. | [Derived model](derived-frame-cost.md) |
| `field_cost_bgm_reattach` | `LEGAIA_FIELD_COST_BGM_REATTACH` | on | The swap poller's stage-6 pass is priced on the frame after a track's install. | [One-off work](field-frame-cost.md#one-off-work-a-frames-tick-runs) |
| `field_cost_vsync_return` | `LEGAIA_FIELD_COST_VSYNC_RETURN` | on | The cutscene films' summed last op falls `61` to `44` and the camera vsyncs off fall `15461` to `12817`. | [A frame's interrupts](frame-cost-terms.md#a-frames-interrupts) |
| `field_cost_wall_from_return` | `LEGAIA_FIELD_COST_WALL_FROM_RETURN` | on | A frame's length counts from the `VSync` return, as its vblanks do. | [A frame's interrupts](frame-cost-terms.md#a-frames-interrupts) |
| `field_cost_clip_quads` | `LEGAIA_FIELD_COST_CLIP_QUADS` | on | A clip-arm model's quads are priced apart from its triangles. | [The field cost terms together](frame-cost-terms.md#the-field-cost-terms-together) |
| `field_cost_crawl` | `LEGAIA_FIELD_COST_CRAWL` | on | The narration crawl's frames land within `1..8` hblanks of retail's ring. | [Derived model](derived-frame-cost.md) |
| `field_cost_score_opening` | `LEGAIA_FIELD_COST_SCORE_OPENING` | on | A frame's wall length includes the note-ons of the vblank it opens on. | [A frame's interrupts](frame-cost-terms.md#a-frames-interrupts) |
| `field_cost_score_events` | `LEGAIA_FIELD_COST_SCORE_EVENTS` | on | A frame is charged the score calc's volume / pan changes and bends in the vblanks it spans. | [A frame's interrupts](frame-cost-terms.md#a-frames-interrupts) |
| `field_cost_score_fade` | `LEGAIA_FIELD_COST_SCORE_FADE` | on | During a fade the score calc costs `24551` cycles a vblank against `7625` (`korb3` `P2[2]`). | [A frame's interrupts](frame-cost-terms.md#a-frames-interrupts) |
| `field_cost_score_flush_voices` | `LEGAIA_FIELD_COST_SCORE_FLUSH_VOICES` | on | The flush is charged a voice for each keyed tone, layered tones included. | [A frame's interrupts](frame-cost-terms.md#a-frames-interrupts) |
| `field_cost_placed_live` | `LEGAIA_FIELD_COST_PLACED_LIVE` | on | `korb3` `P2[2]`'s zero-scale object costs `24764` cycles and priced `12519`; no cutscene film falls. | [Derived model](derived-frame-cost.md) |
| `field_cost_placed_static_arm` | `LEGAIA_FIELD_COST_PLACED_STATIC_ARM` | off | Nearer retail an object, but one hblank a frame carries `bubu2` `P2[2]` from `3` camera vsyncs off to `228` and `conc2` `P2[12]` from `0` to `40`. | [Film pacing](../cutscene/film-pacing-notes.md#price-against-the-film-states) |
| `field_cost_cell_branches` | `LEGAIA_FIELD_COST_CELL_BRANCHES` | off | Nearer retail frame for frame, but the cutscene films' cameras go from `1161` vsyncs off to `1717` (`ropeway` `P2[31]` from `1` to `361`). | [Film pacing](../cutscene/film-pacing-notes.md#frames-that-decide-the-uru-films) |
| `field_cost_static_arm_paths` | `LEGAIA_FIELD_COST_STATIC_ARM_PATHS` | on | `uru` `P2[34]`'s rings cost `1159` cycles over the plain price, `1133` of them on these three paths. | [Derived model](derived-frame-cost.md) |
| `field_cost_counted_paths` | `LEGAIA_FIELD_COST_COUNTED_PATHS` | off | Nearer retail frame for frame, but the cutscene films' cameras go from `1185` vsyncs off to `1991`. | [Frame-cost knobs](knobs-frame-cost.md) |
| `field_cost_cd_sectors` | `LEGAIA_FIELD_COST_CD_SECTORS` | on | A streaming read's sector interrupts are charged to the frames they land in. | [Derived model](derived-frame-cost.md) |
| `field_cost_frame_view` | `LEGAIA_FIELD_COST_FRAME_VIEW` | on | The re-price reads the view the frame draws through. | [Field frame cost](field-frame-cost.md) |
| `field_vram_carry` | `LEGAIA_FIELD_VRAM_CARRY` | on | Retail's VRAM survives a scene load: `opurud`'s cyclers capture `4629` lit texels, the port's fresh build `2492`. | [Field frame cost](field-frame-cost.md) |
| `pager_frame_phase` | `LEGAIA_PAGER_FRAME_PHASE` | on | The cutscene films' summed last-op lag falls `155` to `148` vsyncs. | [The pager on the game frames](../../formats/mes.md#the-pager-on-the-game-frames) |

## Presentation

| Toggle | Env | Default | Why | Evidence |
|---|---|---|---|---|
| `centre_finisher_label` | none | on | Port judgement: retail leaves a finisher's name on the pen of one fixed string. `pin_retail` lowers it. | [Label text and centring](../battle-hud/placement-arts-banner.md#label-text-and-centring) |
| `pal_50hz` | none | off | Opt-in (`--pal-50hz`, the *PAL speed* row on a PAL disc). The NTSC clock is the default on every disc. | [PAL builds](../../reference/pal-builds.md) |

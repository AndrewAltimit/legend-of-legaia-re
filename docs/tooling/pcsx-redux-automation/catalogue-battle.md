# PCSX-Redux probes: battle flow, casts and audio

Part of [PCSX-Redux automation](../pcsx-redux-automation.md): the probes that measure a fight in progress, spell and special casts, and the sound driver. [The catalogue conventions](catalogue-coverage.md#conventions) explain the columns. 

<a id="battle-flow-camera-ui-and-animation"></a>

## Battle

### Flow, rounds and results

| Probe | Captures | Run | Output / answer |
|---|---|---|---|
| [`autorun_battle_state_stream.lua`](../../../scripts/pcsx-redux/autorun_battle_state_stream.lua) | Per-vsync typed battle state via [`probe.battle_state`](../../../scripts/pcsx-redux/lib/probe/battle_state.lua), diffed into newline-delimited JSON (deltas + a full sweep every `LEGAIA_STREAM_SWEEP` vsyncs and on battle enter) | `--fast` | The shared live battle-state event source - [detail](probe-details-2.md#autorun_battle_state_streamlua) |
| [`autorun_round_boundary_hold.lua`](../../../scripts/pcsx-redux/autorun_round_boundary_hold.lua) | One row per battle pass: the glide stepper's return with the flow and action bytes, `ctx[+0x6B2]`, `ctx[+0x6D8]` and the live glide records (`0x801D0B34`), the menu SM's dispatch (`0x801D0C84`) and the action SM's entry | BP core (no `--fast`), a state inside a round's action phase; `LEGAIA_PRESS_X=1` for one saved on the Begin confirm | `passes.csv`: which pass of the round boundary the menu SM's gate holds - [the closing glides and the round boundary](../../subsystems/battle-hud/step-glides.md#the-closing-glides-and-the-round-boundary) |
| [`autorun_victory_timeline.lua`](../../../scripts/pcsx-redux/autorun_victory_timeline.lua) | Battle END sequence per vsync: `0xFE` signal, cause / phase word `_DAT_8007BD2C`, `DAT_8007BD60`, results hold `0x8007BD6C`, pose actor `+0x1DA` / `+0x1D9`, fade template, `game_mode` | a state that resolves on its own; `--fast` | The results-sequencer timeline in [`battle.md`](../../subsystems/battle.md) |
| [`autorun_w4d_cort_flow_writer.lua`](../../../scripts/pcsx-redux/autorun_w4d_cort_flow_writer.lua) | What moves the command-flow byte off the evolved-Cort park value `0x0C` | see detail | [detail](probe-details-1.md#autorun_w4d_cort_flow_writerlua) |
| [`autorun_w1a_koru_strip.lua`](../../../scripts/pcsx-redux/autorun_w1a_koru_strip.lua) | Installs a formation (default Koru `0xB6`) as a rolled encounter does, mashes the command flow; turn counter `ctx[+0x28A]`, phase `ctx[+6]`, the strip's two digit globals; checkpoint per round + every `LEGAIA_CKPT_EVERY` | field state, `--fast`; the formation is synthetic | The `Turns Left / HP Left` strip ([muscle-dome page](../../subsystems/minigame-muscle-dome.md#what-the-strip-looks-like-in-retail)) |

### Camera and drawing

| Probe | Captures | Run | Output / answer |
|---|---|---|---|
| [`autorun_battle_render_capture.lua`](../../../scripts/pcsx-redux/autorun_battle_render_capture.lua) | The battle camera, byte-exact | see detail | [detail](probe-details-2.md#autorun_battle_render_capturelua) |
| [`autorun_battle_cam_orbit.lua`](../../../scripts/pcsx-redux/autorun_battle_cam_orbit.lua) | Per-vsync battle-camera yaw beside its two retail writers | see detail | The idle-orbit rate as a measurement - [detail](probe-details-2.md#autorun_battle_cam_orbitlua) |
| [`autorun_battle_intro_banner.lua`](../../../scripts/pcsx-redux/autorun_battle_intro_banner.lua) | Exec-bps on text-actor spawner `FUN_8003541C` (`$ra`, id, class, seat, box, kind) and teardown `FUN_800355F0`; per-vsync walk of the live list at `gp[+0x148] = 0x8007B460` | a pre-battle state (none is parked on the intro), interp; `LEGAIA_FRAMES` | `w1d_spawns.csv`, `w1d_list.csv`. `FUN_801D9D3C` spawns the intro name banner from immediates ([`battle.md`](../../subsystems/battle.md#the-battle-intro-enemy-name-banner)) |
| [`autorun_results_window_emitter.lua`](../../../scripts/pcsx-redux/autorun_results_window_emitter.lua) | Exec-bp on the OT linker `AddPrim` = `FUN_8003D2C4`, folded by `$ra` with first / last vsync; two full-detail windows (`LEGAIA_FULL_A_LO/HI`, `LEGAIA_FULL_B_LO/HI`) record each packet's GP0 command, colour, XY | interp; `LEGAIA_FRAMES` | `results_window_emitter.csv`. The SCUS window emitter `FUN_8002C69C` runs in battle ([`level-up.md`](../../subsystems/level-up.md)) |
| [`autorun_battle_moveimage_trace.lua`](../../../scripts/pcsx-redux/autorun_battle_moveimage_trace.lua) | Every libgpu `MoveImage` (`FUN_80058490`): caller RA, source RECT, dest | `LEGAIA_TRACE_LOADIMAGE=1` adds `LoadImage` (slow) | Move-VM op `0x40` is the animated-texture strip primitive ([`move-vm.md`](../../subsystems/move-vm.md)) |
| [`autorun_summon_model_base.lua`](../../../scripts/pcsx-redux/autorun_summon_model_base.lua) | Exec-bp on the shared spawn stager `FUN_80021B04`: `$gp`, the `gp+0x754` global (`model_sel` additive base), its value, the part record's `model_sel` / `flags` | `gimard_summon_start` or an enemy special-attack frame | The base both summon and move-power effect records share |

### Attacks and animation

| Probe | Captures | Run | Output / answer |
|---|---|---|---|
| [`autorun_melee_string_trace.lua`](../../../scripts/pcsx-redux/autorun_melee_string_trace.lua) | Per vsync: attacker and target live / body pairs, facing, committed / queued clip, `+0x1DC`, anim cursor; every `FUN_8004E2F0` return with its caller; every `FUN_80050BB8` push | a mid-fight state; `interp`; `LEGAIA_QUEUE=0d0f0e` injects a swing string at the attacker's `0x0A`, `LEGAIA_TARGET_HP` keeps the target standing until then (`gimard_burning_attack`) | The strike loop's commit reach snap in [`battle-action.md`](../../subsystems/battle-action.md) |
| [`autorun_w4d_melee_grunt_gate.lua`](../../../scripts/pcsx-redux/autorun_w4d_melee_grunt_gate.lua) | Which `s7` definition an ordinary party swing carries into the melee grunt gate | see detail | [detail](probe-details-1.md#autorun_w4d_melee_grunt_gatelua) |
| [`autorun_juggle_window.lua`](../../../scripts/pcsx-redux/autorun_juggle_window.lua) | 1-byte Write watch on `+0x1F7` of each populated actor in `&DAT_801C9370[0..11]` (writer `pc` + anim-tick registers) + exec-bp on juggle store `0x801ECA80` | `battle_noa_miracle_art_combo`, `party_basic_attack_vs_gobu_gobu` (with `LEGAIA_PRESS_X=1`), `rim_elm_queen_bee_battle` | [`battle-formulas.md`](../../subsystems/battle-formulas.md#the-juggle-window---what-makes-a-monster-juggleable) |
| [`autorun_approach_hazard.lua`](../../../scripts/pcsx-redux/autorun_approach_hazard.lua) | Plays a fight by itself (a masher keyed on the command-flow byte `ctx[+0x06]`, ring choice per member from `LEGAIA_PLAN`) and logs every actor's `+0x1D9` / `+0x1DA` / `+0x1DC`, each rise and fall of `+0x1DC` bit 2, every approach start and any `0x19` park | `--fast`, a battle at its round prompt | How long the exit-to-idle flag lives against the action states ([`battle-action-exit-gates.md`](../../subsystems/battle-action-exit-gates.md#why-a-hit-alone-cannot-arm-it)) |
| [`autorun_anim_node_tick_caller.lua`](../../../scripts/pcsx-redux/autorun_anim_node_tick_caller.lua) | Entry of the anim-node tick `FUN_80047430` (no static `jal`): dedupes by `$ra`, decodes the branch at `$ra-8`, dumps the ra-chain | `party_basic_attack_vs_gobu_gobu` | The indirect dispatch site ([`open-rev-eng-threads.md`](../../reference/open-rev-eng-threads.md)) |
| [`autorun_w7c_steal_oracle.lua`](../../../scripts/pcsx-redux/autorun_w7c_steal_oracle.lua) | Optional synthetic gates (steal passive bit, Items Up bit, enemy HP, forced `rand() % 100`); every step of the death-commit steal arm of `FUN_8004AD80`, every steal-table reader, every bag writer | battle state | [`steal-table.md`](../../formats/steal-table.md#retail-steal-capture) |

### Arts

| Probe | Captures | Run | Output / answer |
|---|---|---|---|
| [`autorun_arts_list_capture.lua`](../../../scripts/pcsx-redux/autorun_arts_list_capture.lua) | One saved state per page of the arts entry's Triangle list, each once the window's slide counter `0x801F4E0A` has settled at 12; pad only | `--fast`, a state parked in the arts entry (`arts_bar_*`); `LEGAIA_PAGES` | `arts_list_p<N>.sstate` + screenshot: the corpus's `arts_list_*` states ([`minigame-muscle-dome.md`](../../subsystems/minigame-muscle-dome.md#the-triangle-arts-list)) |
| [`autorun_arts_exit_frames.lua`](../../../scripts/pcsx-redux/autorun_arts_exit_frames.lua) | A screenshot every vsync after one press in the arts entry, with an optional direction press ahead of it; pad only | `--headless`, a state parked in the arts entry (`arts_bar_*`); `LEGAIA_BTN`, `LEGAIA_PRE`, `LEGAIA_SHOTS` | `f<k>.raw` screenshots: the entry's exit slides ([`minigame-muscle-dome.md`](../../subsystems/minigame-muscle-dome.md)) |
| [`autorun_super_art_action_queue.lua`](../../../scripts/pcsx-redux/autorun_super_art_action_queue.lua) | Reads + range-watches the party actors' `actor[+0x1DF..+0x1F2]` stream via the `0x801C9370` table | arts-input battle state | The real Super / Miracle queue; Noa's Miracle matches `miracle.rs` byte-exact ([runbook](../super-art-queue-capture.md)) |
| [`autorun_super_art_input_replay.lua`](../../../scripts/pcsx-redux/autorun_super_art_input_replay.lua) | Optional injected directions (`LEGAIA_INPUT_SEQ`, edge-only pad override); CSV of every change to all three `+0x1DF..+0x1F2` queues | arts-input state. Catalogued states' bars (Gala 5 / Noa 8 blocks) are too short for a Super (9-15 inputs); the pad override can segfault after ~7-9 press cycles, so prefer manual input | Injected directions append 1:1 as raw queue bytes; with an empty sequence it is a pure observer |
| [`autorun_super_art_queue_builder.lua`](../../../scripts/pcsx-redux/autorun_super_art_queue_builder.lua) | Watches `ctx[+0x274]` (`*(0x8007BD24)+0x274`) | battle state | A turn-order diagnostic: that word is the active-actor index (`FUN_801DABA4`), not the art queue ([runbook](../super-art-queue-capture.md)) |

### Collecting states

| Probe | Captures | Run | Output / answer |
|---|---|---|---|
| [`autorun_battle_harvest.lua`](../../../scripts/pcsx-redux/autorun_battle_harvest.lua) | From a field state: walks until an encounter, plays each round with Spirit, and saves a raw state when a monster's action sits in a mid-action state (strike loop `0x1E`, cast `0x2B` / `0x2C`, module `0x6F` / `0x70`); pad only without `LEGAIA_WANT` | `--fast`, a retail field state; `LEGAIA_MAX_CAPS`, `LEGAIA_PER_KEY`, [`LEGAIA_WANT`](../capture-coverage.md#filling-the-worklist) | `<prefix>_m<id>_c<cat>_q<id>_<scene>_st<state>_v<vsync>.rawsstate`: corpus candidates for the [capture-coverage](../capture-coverage.md) worklist's enemy attacks; with `LEGAIA_SCENES=1` also one `<prefix>_scene_<label>_v<vsync>.rawsstate` per scene the walk reaches, once it has settled and the player moves |

## Cast modules and battle voice

Background for this group: [`cast-module.md`](../../subsystems/cast-module.md).

### Phases of a cast

| Probe | Captures | Run | Output / answer |
|---|---|---|---|
| [`autorun_w3a_cast_oracle.lua`](../../../scripts/pcsx-redux/autorun_w3a_cast_oracle.lua) | **Drives** a cast: rewrites the acting party seat's queued action (`+0x1DE` / `+0x1DF` / `+0x1DD`) at the seed gate `ctx[7] == 0x0A`. Per-vsync module phase + actor mirror, a row per module tick (five prologue VAs armed), every damage-wrapper call + return; dumps the `0x801CF4EC` arm table with decoded `jal` targets | battle state, interp | The per-arm table in [frame gating](../../subsystems/cast-module/timing.md#frame-gating-measured) |
| [`autorun_capture_arm_gating.lua`](../../../scripts/pcsx-redux/autorun_capture_arm_gating.lua) | Enemy-cast sibling: converts the monster seat's already-rolled action; counts dwell in module ticks off the single dispatcher `FUN_801F2160` (`jal 0x801F2160` occurs once in PROT 0898, at `0x801E50C8`); twelve body VAs armed; countdown word + frame-step pair | battle state, interp | [The fourteen measured arms](../../subsystems/cast-module/timing.md#the-fourteen-measured) |
| [`autorun_rage_delegated_pick.lua`](../../../scripts/pcsx-redux/autorun_rage_delegated_pick.lua) | Pokes the Rage passive (`record +0xF8 \|= 0x2000`) into the seats of `LEGAIA_RAGE_SEATS` and the bare delegation group (`actor +0x16E \|= 0x380`) into those of `LEGAIA_STATUS_SEATS`, drives the round prompt off `LEGAIA_PAD_SCRIPT`, and write-watches every party seat's `+0x1DD..+0x1E6` with the `FUN_801F0450` / `FUN_801EED1C` entries and a flow / action-SM / stream timeline | `battle_gaza2_prompt`, interp | [What a Rage seat's turn plays](../../subsystems/battle-action-helpers.md#what-a-rage-seats-turn-plays) |
| [`autorun_delilas_enemy_cast_watch.lua`](../../../scripts/pcsx-redux/autorun_delilas_enemy_cast_watch.lua) | Phase `ctx+7`, module phase `ctx+0x279`, the slot-B word, a change-log of caster and victim `+0x1D8..+0x1F4` | a natural enemy cast | The staging timeline; ordered the walk tables in [monster-animation.md](../../formats/monster-animation.md#a-special-attack-can-be-a-chain-of-entries) and exposed 960's paired stage / confirm gate |
| [`autorun_enemy_steal_bag_draw.lua`](../../../scripts/pcsx-redux/autorun_enemy_steal_bag_draw.lua) | Seeds bag slots with holes, forces PROT 0941's enemy Steal; every draw of the rejection sampler (`0x801F7864`, up to `0x400` attempts) with its three tests, the `FUN_80042310` consume call, the active window `gp[+0x2D2..+0x2D6]` | battle state, interp | The draw is over all 256 slots, the removal is window-bounded |
| [`autorun_slippery_budget_gate.lua`](../../../scripts/pcsx-redux/autorun_slippery_budget_gate.lua) | Write watch on slot-B effect budget `_DAT_8007BDC0` + exec-bps on gate read `0x8004818C` and the `jal 0x801F7B88` at `0x800481A0`, each with the loader-B tracker | battle state, interp | The arm is an in-battle per-frame path the battle-end signal closes ([`cast-module.md`](../../subsystems/cast-module/anatomy.md#the-arm-is-an-in-battle-frame-path-not-a-teardown)) |
| [`autorun_w3a_slippery_call_frame.lua`](../../../scripts/pcsx-redux/autorun_w3a_slippery_call_frame.lua) | The cast oracle's injection aimed at action id `0x92`, so PROT 0920 is resident and `_DAT_8007BDC0` non-zero; bps on `0x8004818C`, `0x800481A0`, `0x801F7B88` | battle state, interp | SCUS's one fixed-VA call into slot B firing (the only Slippery mid-cast backup is a mednafen state) |
| [`autorun_panel_still_arm_census.lua`](../../../scripts/pcsx-redux/autorun_panel_still_arm_census.lua) | Both of PROT 0978's streaming families (four `int.tim` index sites with their `LoadImage` calls, four field-restore ones), phase machine `FUN_801F6B24` + its counter; residency-gated | interp; `LEGAIA_OT_EVERY` adds a coarse `DrawOTag` tally (no tally is not evidence) | Records a zero when the panel still never loads. Slot B is shared, so ungated bps at these VAs count another image's code |

### Boss casts by a party member

A party member that is made to cast a boss special hangs at entry `0x0B`. These probes look for the cause.

| Probe | Captures | Run | Output / answer |
|---|---|---|---|
| [`autorun_player_special_cast.lua`](../../../scripts/pcsx-redux/autorun_player_special_cast.lua) | Forces a party actor's action to a capture-class boss cast (category 2, spell `0x7A`) | natural battle state | Module PROT 959 runs it end to end |
| [`autorun_special_cast_stall.lua`](../../../scripts/pcsx-redux/autorun_special_cast_stall.lua) / [`_chain_dump`](../../../scripts/pcsx-redux/autorun_special_cast_chain_dump.lua) / [`_row_poke`](../../../scripts/pcsx-redux/autorun_special_cast_row_poke.lua) | Read-bp on the wild `0x08044880` at the phase boundary (pc / ra); every actor's render fields + the effect pool; a re-pointed action-bank row before the cast | battle state, interp | The cause of the player-cast hang at entry `0x0B` |
| [`autorun_special_cast_alias_row.lua`](../../../scripts/pcsx-redux/autorun_special_cast_alias_row.lua) | Forced cast from `LEGAIA_CAST_SLOT`, optional row-`0x0B` -> row-`0x0A` alias, optional RAM injection (blob or word pokes), finale trace | battle state | Experiment rig for the same hang |
| [`autorun_special_cast_enemy_control.lua`](../../../scripts/pcsx-redux/autorun_special_cast_enemy_control.lua) | Forces the first monster-seat actor to the same cast (`+0x1DE/+0x1DF/+0x1DD` pokes) | battle state | The control: a player-cast anomaly checked against the retail caster kind |

### Voice and cues

| Probe | Captures | Run | Output / answer |
|---|---|---|---|
| [`autorun_cast_voice_xa.lua`](../../../scripts/pcsx-redux/autorun_cast_voice_xa.lua) | One Seru cast's CD-XA chain: cast-audio dispatcher `FUN_801F3990`, cue dispatcher `FUN_8004FCC8` (both decline gates at entry), clip starter `FUN_8003D53C` with `(clip slot, filter channel, duration)`; `xa_start.csv`, the cycle of each start and CD level set | injected cast, interp | Confirms [the cue census](../../subsystems/cast-module/cast-voice.md#the-casts-own-cd-xa-voice); the character-banded cue does not fire on a cast |
| [`autorun_arts_voice_parity.lua`](../../../scripts/pcsx-redux/autorun_arts_voice_parity.lua) | A typed arts string (`LEGAIA_INPUT_SEQ`, edge-only pad) and every selector call `FUN_8004C140`, clip start `FUN_8003D53C` and cue `FUN_8004FCC8` with the strike cursor `ctx[+0x15]` and clip latch `ctx[+0x243]`; per-seat committed-clip rows; optional per-vsync rows (`LEGAIA_TRACE_SEAT`: rate byte, clips, frame step, frame counter, anim cursor, sampled `pc`) | arts-input state (`arts_bar_ideal_noa_fangs`), interp | The retail side of `parity`'s `arts_voice_retail_capture_disc` ([arts shout](../../subsystems/battle-action-helpers.md#tactical-arts-shout-xa2--xa4--xa6)) |
| [`autorun_spirit_item_cue_band.lua`](../../../scripts/pcsx-redux/autorun_spirit_item_cue_band.lua) | Hijacks the action category at seed state `0x0C` (arm head `0x801E2BFC`) to reach jump-table slot `0x3D`, the one caller of `FUN_801F3990`; taps both category arms, `0x3C`, `0x3D`, the guard store, the dispatcher, its band `jal`, the clip starter | battle state, interp | Every driven item action fires the band. A Magic injection cannot reach it: the category-2 override to `0x3C` needs a spell id `< 0x65` |
| [`autorun_cast_cue_band_sweep.lua`](../../../scripts/pcsx-redux/autorun_cast_cue_band_sweep.lua) | Whether the character-banded cue band ever fires on a player cast | see detail | [detail](probe-details-2.md#autorun_cast_cue_band_sweeplua) |

## Audio

### Levels and traces

| Probe | Captures | Run | Output / answer |
|---|---|---|---|
| [`autorun_audio_trace.lua`](../../../scripts/pcsx-redux/autorun_audio_trace.lua) | Multi-frame retail trace for the audio-trace parity oracle | see detail | [detail](probe-details-2.md#autorun_audio_tracelua) |
| [`autorun_keyon_census.lua`](../../../scripts/pcsx-redux/autorun_keyon_census.lua) | Exec-bps on libsnd note-on `FUN_80066308`, allocator verdict `0x80066C84`, `SpuSetKey` `FUN_8006B854`; SFX cue key-ons `FUN_80065034`, ring pushes + ring-id write watch, motion-VM cue pushes, CD-XA one-shots; clock rows with BGM id, PROT index, mute masks; `LEGAIA_TRACK` word-change rows, `LEGAIA_XP_TO_LEVEL` EXP poke | interp; reads no SPU state, so counts are exact at any speed | Input to `legaia-engine audio-trace --retail-keyon-csv` ([audio.md](../../subsystems/audio/trace-oracle.md#count-the-key-ons-not-the-edges)) |
| [`autorun_audio_level_watch.lua`](../../../scripts/pcsx-redux/autorun_audio_level_watch.lua) | Injects a summon from a pre-cast battle state; write watches on the duck cell `0x8007B910` and the applied level `0x8007B6EC` (pc / ra per store), one row per vsync with both words and each sequence record's `+0x58` | interp (the watches are Lua breakpoints) | Pins `FUN_8001698C`'s once-a-frame level apply ([audio.md](../../subsystems/audio/port-sequencer.md#a-sequence-volume-change-re-volumes-the-held-notes)) |
| [`autorun_continue_level_watch.lua`](../../../scripts/pcsx-redux/autorun_continue_level_watch.lua) | From the Continue grid presses a Load through its confirm; write watch on the live level `0x8007B910` (pc / ra per store), one row per vsync with the level, the applied level, the card sub-mode, the launch ramp and each sequence record's `+0x58` | interp (the watch is a Lua breakpoint) | Names the `LaunchFade` store at `0x801DFA58` ([audio.md](../../subsystems/audio/state-sweep.md#the-load-fades-the-title-theme)) |
| [`autorun_movie_bgm_audibility.lua`](../../../scripts/pcsx-redux/autorun_movie_bgm_audibility.lua) | Starts a mid-game movie by the `4C E2` op's two stores (`LEGAIA_FMV`), a tile poke (`LEGAIA_POKE_POS`) or CROSS taps (`LEGAIA_MASH_EVERY`); streams the SPU (`LEGSPU01`, [`probe.spu`](../../../scripts/pcsx-redux/lib/probe/spu.lua)) with mode + BGM words | `LEGAIA_CALL` / `LEGAIA_FLAGS_OR` run one op-`0x35` arm first (interp only) | Whether the field score is audible under a movie ([`audio/bgm-control.md`](../../subsystems/audio/bgm-control.md#movies-and-the-score)) |

### Timing inside a vsync

| Probe | Captures | Run | Output / answer |
|---|---|---|---|
| [`autorun_frame_span.lua`](../../../scripts/pcsx-redux/autorun_frame_span.lua) | Cycle of each frame end's `VSync(n)` return, each CPU-done and each vsync | interp | A field frame's span against its CPU time ([span of a loaded frame](../../subsystems/cutscene/record-pacing.md#a-loaded-frames-span)) |
| [`autorun_vblank_chain.lua`](../../../scripts/pcsx-redux/autorun_vblank_chain.lua) | Cycle stamps of the vblank chain (exception vector, libetc dispatcher, the libsnd chain, calc, flush, KON) and the CD / DMA callbacks | interp | Where in its vsync the calc runs ([the calc's place in the vblank](../../subsystems/audio/pcm-cast-core.md#the-calcs-place-in-the-vblank)) |
| [`autorun_seq_calc_clock.lua`](../../../scripts/pcsx-redux/autorun_seq_calc_clock.lua) | Cycle and vsync of each libsnd calc `FUN_80062F98` and each KON write | interp | A skipped or doubled calc, or a KON outside its calc ([key-on timing](../../subsystems/audio/trace-oracle.md#a-key-on-is-never-deferred)) |
| [`autorun_kon_cycle_watch.lua`](../../../scripts/pcsx-redux/autorun_kon_cycle_watch.lua) | CPU cycle of each per-frame flush and each KON write | interp | Where inside a vsync a sequence's key-ons reach the SPU |
| [`autorun_ring_drain_kon.lua`](../../../scripts/pcsx-redux/autorun_ring_drain_kon.lua) | A battle ring cue's drain, the next sound-tick flush and its KON write, with the frame's open and cost | interp | Which vblank a drained cue keys on |
| [`autorun_score_first_key.lua`](../../../scripts/pcsx-redux/autorun_score_first_key.lua) | The field score's play flag, read offset and voice records at each vsync sample and each calc, beside each KON write | interp | Where the first key falls against the attach and the walk film's sample ([open threads](../../reference/open-rev-eng-threads.md)) |

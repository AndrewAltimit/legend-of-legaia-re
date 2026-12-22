# Live-audit triage: state no host sets up

Part of [live-audit triage](../live-audit-triage.md): rows whose port reads state no host seeds, the settled and open rows, and state a scene change carries.

The audit asks whether a port is reached. A kernel whose reader is live passes
even when the input it reads was never installed: it runs correctly on an empty
table or a zero word, and the game silently misbehaves. Nothing panics, so only
a player on that exact path notices. `scripts/ci/unset-state.py` is the
instrument. It walks the audit's two call graphs from the play hosts alone
(`play-window` and the wasm play exports, with no parity, CLI or viewer root)
and prints three tiers: A, a setter (`install_*`, `set_*`, `seed_*`, `load_*`,
`with_*` and kin) no play host reaches, writing a field live code reads; B, a
field live code reads whose every writer is unreached; C, a field live code
reads that nothing writes beyond its zero value.

It prints and asserts nothing, because it cannot be precise. Fields match by name
and receivers are untyped, so a field name two structs share is skipped unless
`--shared` asks for it, and a kernel input struct filled by a literal `0` reads as
tier C by design. A literal written through a `use ... as` alias counts for the
aliased struct, and a `const fn` builder that a `const` table calls counts as
setup, like the table's own keys. A write through a `RefCell`'s `borrow_mut()` counts as a write to
the field it borrows, so a host's per-frame carry cell is not a tier C row. `--soft` judges writers on the receiver-gated graph, which
finds more and invents some; `--loose-readers` counts readers on parked kernels.

A row settles the way any audit row does, from the disassembly:

1. Find retail's writer of the word the field mirrors. An unnamed writer is a
   thread, not a verdict. Read the addressing too: a doc naming a word off the
   wrong `lui` makes a wrong row look finished.
2. If retail writes it on a path a player reaches, name the chain to a host root
   and install it. An engine entry both hosts run is the only acceptable seat, so
   [`host-drift.md`](../host-drift.md) has nothing to catch.
3. If the port does the job elsewhere, or retail's word never changes, say so here.
   Delete the field when nothing but a test would miss it. Never write a fake wire.

## Settled rows: wired

| Field | Retail word | What a player saw |
|---|---|---|
| `art_innate_caps` | `0x801F686C`, set in the overlay image | a Hyper Art's arrows taught it without its book |
| `arts_banner_seat_flags` | `ctx[+0x28D + seat]`, `0x801EF5A8` | a Miracle Art read `HYPER` and drew the fanfare's `rand()` |
| `hit_counter` | `ctx[+0x24C]`, `0x801DC31C` | a bounded hit loop waited out its clip |
| `battle_command_cross` | option `0x800846C8` | the first spar explained the wrong entry style |
| `select_attack_automatic` | option `0x800846C4` | on Automatic, the Hyper Arts lesson could not be passed |
| `BannerInputs::ctx_override_slot` | `ctx[+0x24B]`, `0x801E6E30` | a group cast on one monster raised the group banner |
| `HudInput::short_idle` | `_DAT_8007B5F4`, `0x801DA704` | after a fight the party readout waited its full idle instead of coming up with the pad |
| `HudInput::scratch_suppress` | `_DAT_1F800394 & 0x0800_0000`, `0x801D0DA4` | the party readout drew in the scenes whose script raises the menu lock (`2E 1B`) |
| `BattleActionHost::pad_held_32` | `_DAT_8007B938`, `0x801E5978` / `0x801E6090` | a button held through a failed run's message or a level-up banner waited it out |
| `CabinetInput::pad_edge_alt` | `_DAT_8007B938`, `0x801CFA6C` | a direction held on the Baka Fighter player select stepped the cursor once |
| `BattleSidebandInputs::pad_edge` | `_DAT_8007B938`, `0x8005638C` | a button held through the sparring fight's opening caption waited it out |
| `DevMenuSession::equip_slot_bits` | equip record `+7` through the item table, `0x801E5A58..0x801E5A8C`; weapon bytes `0x8007B42C` | the developer menu's `EQUIP` confirm put every item on the body byte, and Noa's weapon on Vahn's weapon byte |
| `VictorySequence::pose_actor`, `BattleActionHost::first_monster_id` | `ctx[+0x13]`, stored by the victory arm (`0x801E66EC..0x801E6760`); `DAT_8007BD0C[0]` | the leader struck every win pose, whoever finished the fight, and Songi's two fights posed the wrong seat |
| `TransitionGlobals::phase5_selector` | the build halfword `DAT_8007B8C2`, non-zero on the retail disc | nothing on screen: the intro's recorded effects named the dev build's by-path lookup at phase 5 |
| `BattleTintInputs::prev_colour`, `prev_weight` | node `+0x74` / `+0x78`, kept by the no-lanes arm of `FUN_8004A908` | a lone scripted monster greyed out at the end of its defeat fade drew with its baked shading instead of the stamp's grey |
| `DialogState::box_register` (the dropped `FieldEvent::SceneRegisterWrite`) | scene block `+0x10` / `+0x12` / `+0x14`, written by op `0x4F` (`0x801E0C0C`) and read by the pager (`0x801D9958`, `0x801D96B0`) | every caption a script moved or unframed drew framed at the top, and every title card frameless mid-screen |

The short-idle marker was not partial once its missing terms were read off
the disassembly: the scene-entry arm's warp test is `_DAT_8007B6B0 != 0` (the
`beq v0,zero` at `0x801D0E0C` goes to the position compare), and the term that
holds the arm after a fight is `_DAT_8007B6B4`, the post-load hold every map
install leaves (`FUN_8003ADAC`, `0x28`). Seating that hold also fed the pad
controller and the encounter roll their retail gate
([`world-map.md`](../../subsystems/world-map/panel-actors.md#fun_801d0d38---the-field-party-hud)).

`_DAT_8007B938` is the pad pump's AND over its 32-vsync ring of held words
(`0x80018594..0x800185BC`), which the engine has always computed
(`RetailPadState::held_32`) and no reader took. The three rows above are the
readers that `or` it into the press for a skip or a cursor step. Three more are
wired the same way: the command flow's `s2` (`0x801D0804`, `0x801D0B18`,
`World::battle_command_s2`), the Muscle Dome hub's skip snapshot `DAT_801D1A9C`
(`0x801CF8B4`, `World::tick_muscle_hub`) and the Fatal Decision wheel's stop
(`0x801F76D0`, `World::fatal_decision_view`). The command flow runs once a
battle frame and the engine once a vsync, so its window counts on the tick
that opens a frame only, and the arts entry's exhausted-pool scan waits while
the window holds a direction (a PCSX-Redux run from `gaza2_card_first_menu`
holding Left: one arrow a pass from 33 vsyncs in, the flow in `0x50` until
release). A Muscle Dome round is an ordinary battle on both play hosts
(`World::start_muscle_battle_leg`, `FUN_801D1510`), so its command flow is this
one and reads the window at the battle's pass rate, as retail's round does
through the same `FUN_801D0748`. Only the minigames page's standalone dome
session (`DomeSelectPad`, `MuscleDomeSession::select_input`) still reads the
edge alone: it counts one pass a call and keeps no battle frame clock, so the
window folded in there would repeat faster than retail's pass.

The tint pass's kept words are the defeat fade's. Arm 2 of `FUN_80050120`
stamps the blend word `+0x0C = 0x1000` every pass, so each lit fade frame takes
the plain arm (`weight = blend`, `colour |= top`) and the node holds `0x1000`
with the mode byte once the lanes are spent: a `--watch` on Thunder Punch's
killed target (`battle_garmel_party_gala_thunder_punch_open`) reads `+0x78 =
0x1000` from the fade's first pass to its last drawn frame, and the Gimard
results hold (`battle_results_gimard_retail`) keeps `0x85000000` / `0x1000` on
the faded body. The words reach the pixel only under the lone-monster grey gate:
its stamp is a whole-word store of the opaque `0x00808080` (`0x800482DC`),
drawn (`0x800482E0`) before the pass re-tints, so the body takes the cue at the
kept weight `0x1000` and draws whole in the stamp's grey. The engine reads the
fade's two words (`World::battle_actor_draw_plan`) and lets a stamped draw take
the cue (`BattleActorDrawPlan::grey_stamped`). The literal `fade: 0` is not one
of them: `+0x226` is the additive fade the plan already reads.

## The pump's raw layout

`World::set_pad` hands the raw `PadButton` word to the retail pump, so
`RetailPadState::held`, `pressed` and `held_32` are raw words under packed
names ([`pad::retail_packed`](../../../crates/engine-system/src/pad.rs)). A
reader that tests one against a retail mask must pack it first, or the mask
names other buttons: packed `0xF000` (the D-pad) is raw Triangle, Circle,
Cross and Square. Three readers did not, each with a visible fault:

| Reader | Retail mask | What a player saw |
|---|---|---|
| `World::fog_dpad_held` | `_DAT_8007B850 & 0xF000`, `0x8003F6D8` | fog by the player thinned faster under a held face button (the run button among them) instead of a held direction |
| `World::pick_victory_pose` | `_DAT_8007B850 & 0x0800` and the pick masks, `0x8004EAF4..0x8004EB8C` | R1 armed the held-button win pose instead of Start, and Start + a direction never picked one |
| `World::tick_muscle_hub` | `DAT_801D1A9C & 0xF4`, `0x801CFBE0` / `0x801CFFE4` | the D-pad hurried the Muscle Dome hub's cards and tally, and Cross did not |

A reader that only tests the word for zero (`BattleActionHost::pad_word`, the
side-band skip) needs no packing.

The two options were misnamed: `0x801F6C60` is `lw v0,0x46c8` off `lui v0,0x8008`,
which is `0x800846C8`, not a `0x801D46C8` overlay word that "clears on the first
prompt". The hit-loop word is not a counter: `0x801E43CC` clears it and case `1`
of `FUN_801DC0A0` stores `0xFD`, and nothing increments it.

## Settled rows: no wire owed

| Row | Why |
|---|---|
| `install_man_formation` | a test driver; a live carrier arms through `install_field_carriers` |
| `install_world_map_entities`, `_with_configs` | test drivers; scene entry uses `install_world_map_entities_at` |
| `set_art_name_table` | names only the `Learned <art>!` string no host draws |
| `AudioState::dual_mode_gate` | retail boots it `0` and nothing sets it |
| `FieldLocomotion::forced_slow` | a test driver; `scene_save_allowed` is the retail word |
| `FieldActorInputs::ambient_gate` | moot: every caller's flags carry `MOVING_CLASS` |
| `DamageFinish::floor_rand` | the live path is `damage_finish_lazy`, which draws on demand |
| `SpellSnapshot::target_weakness` | the faithful predamage kernels replace that magnitude |
| `RecordsScreenView::treasure_*` | the dev menu's records page only |
| `WorldMapController::scene_base` | the kingdom falls back to the scene label, so a real base changes nothing |
| `TitleCardStatus` | the card flow is `engine-menus`' memory-card session; the title tick sees no card |
| `CatchHudState::line_extent` | `DAT_801D9178`'s one writer stores zero (`sw zero` at `0x801CF894`, the fishing reset arm); retail's readout term is always `0` |
| `slot_machine::roll_to_row` | the frame-free `stop_reel`'s collapsed roll-in, which no host calls; the per-frame port of `FUN_801d0554` is `SlotMachine::roll_reels`, so the helper carries `REF`, not `PORT` |
| `LevelUpTracker::with_stat_gain`, `_gains` | scene entry installs `with_growth_tables` (`World::retail_progression`); the flat rate feeds only the fourth slot, which `DAT_800769CC` has no record for (`GROWTH_CHAR_COUNT = 3`) |
| `EncounterEntry::with_min_gate` | the generic tracker's own rule; the live roll is `RegionEncounterTracker` (`FUN_801DA51C`), which has no minimum-step word |
| `SfxEntry::with_voice` | retail picks a cue's voices by the drainer's cursor (`FUN_80016B6C`); a pinned first voice has no retail source |
| `ListenerState::mute_and_release` | `_DAT_8007B9EC`'s one store is the transition actor's hand-off (`0x80021AE0`), the tick it writes mode `2` (`0x80021AEC`); the field entry runs the emitters' arm on that beat (`World::release_scene_emitters`) |
| `SceneTransitionInput::start_gate`, `stream_busy` | `_DAT_8007BC20` and `FUN_8003DE7C(1)` are CD-stream busy words (writers `0x8003D65C`, `0x8003EB78`); the port reads whole entries synchronously |
| `WorldMapController::horizon_alt_band` | `_DAT_8007B74C` is the back-buffer page flag the frame flip toggles (`0x80017284`, `0x800176D8`); the port composes one frame, so the first band is the right one |
| `HubEnv::progress_a`, `progress_b` | `_DAT_8007B868` is the dual-mode word (`dual_mode_gate` above) and `_DAT_8007B98C` the debug-mode word ([`boot.md`](../../subsystems/boot.md)); a retail boot leaves both clear |
| `BattleTutorial::box_up` | retail's `ctx[+0x6B2]` is the glide stepper's return; the engine stages each edge's emission until the menu reads its pad (`BattleState::tutorial_boxes_due`) instead of suppressing the dispatch |
| `RecipientWindowRects::party_compare` | the picker script `0x801E4E84` opens window 36 alone; window 41 is the whole buy flow's and draws through `shop_screen_draws` |
| `SubScreenInput::sellable_items_available`, `spinner_result` | the shop's mode select runs in the shop session (`shop_cues::shop_root_labels` greys Sell on the same bag scan); the save screen machine opens only the card contexts |
| `StatusModifiers::immobilised_eva_mult`, `FieldLocomotion::action_params` | tuning defaults written by `Default`, which the tool reads as a zero; the values are the intended ones |
| `SeqChannel::tempo_step`, `tempo_target`, `tempo_remaining` | the tempo slide `FUN_800649B0` is armed by flag bits `0x40` / `0x80` with `+0xA8` / `+0xAC` / `+0x4E`; SCUS only clears those bits (`0x80064A18`, `0x80064BA8`, `0x80064BC4`) and zeroes those fields (`0x80061E1C..0x80061E4C`, `0x800645F0..0x80064620`). The libsnd accelerando / ritardando setters are not linked, and the disc's ritardandos are tempo metas ([`seq.md`](../../formats/seq.md)) |
| `AmbientEmitter::actor_x`, `actor_y` | the emitter's point arm; its one spawn site (`0x801D6FD8`) stores the scene arm (`+0x1A = 1`), so the port carries no spawn for the point arm |
| `BattleActionCtx::charm_widen` | the randomizer's `0x801E6638` edit; retail's mask is `0x4`, which `false` is |
| `Camera::follow_slot` | an engine framing choice, not a retail word; the field camera follows the player |
| `FieldCtx::field_90` | op `0x49` sub-op 1 stores it into `_DAT_8007B44C` (`0x801E09C8`), and the save driver it opens overwrites that word with the scene name on its first step (`0x801DAF4C..0x801DAF58`), before either reader (`0x801E1A28`, `0x801E1D9C`) runs |
| `TopLevelView::cursor_static` | the pause list's cursor word never carries `0x1000`: the root picker masks `DAT_801E46BC` to its row on entry (`0x801D6B64..0x801D6B78`), and the four routines that raise the bit are the shop's mode select's (`0x801DB270`, `0x801DB3F8`, `0x801DBCB8`, `0x801DBDF4`) |
| `SettleInputs::warp_timer`, `warp_hold` | the settle head's hop probe is the caller's: `World::step_field_vertical` tests the same pair (`_DAT_8007B6B0`, `_DAT_8007B6B4`, `0x801D1C6C..0x801D1CA8`) through `field_warp_tile::pad_suppressed` with the step delta, and hands the head zeros |
| `TransitionGlobals::bgm_voice_id` | read only by phase 0's `SsSeqSetVol` re-apply (`FUN_80062004`), which restores the live level to a field track the engine already plays at it; the effect is a disclosed no-op |
| `FieldActorInputs::path_target_present` | it gates `FieldMotionDispatch::run_spline` alone, which no caller reads: the arm it names is the dialogue state machine `FUN_80039B7C`, driven by `World::drive_inline_dialogue` |
| `DevMenuSession::closed_gate` | `_DAT_8007B868`, the dual-mode word (`dual_mode_gate` above) |
| `BattleState::forced_monster_ground` | a cast-sequence capture seat, written by the native host's debug seeding through a tuple assignment the tool does not read as a write |
| `AmbientScene::camera_y` | written beside `camera_x` by an array pattern (`[scene.camera_x, scene.camera_y] = centre` in `World::tick_cutscene_elements`), which the tool does not read as a write |
| `BattleVoiceCtx::suppress` | `ctx[+0x26B]` is up for the win-pose stream alone, and the pass already declines on the battle-end byte (`World`'s `voice_seek`) |
| `TransitionGlobals::bundle_handle`, `TransitionResponses::load_busy` | `DAT_8007BAAC` is the pointer the battle bundle's read left and `FUN_8003DE7C(1)` the drive's busy poll; the engine resolves the bundle by index as the fight is entered and reads it whole, so the handle has no value and the poll answers idle |
| `HandBob::animated`, `clocked` | the bob is applied to the marks after composing (`bob_marks` in `pause_screens`, off `World::pause_cursor_bob`), so the composer's own offsets stay zero on purpose |
| `TexCache::page_x`, `page_y` | written by `TexCache::set_page` through a tuple assignment the tool does not read as a write |
| `SceneTransitionInput::pending_index`, `staged_index` | the scene-change actor's block indices (`_DAT_8007B9A0`, `DAT_8007B768`); no host builds the input - a scene change is `World::pending_named_scene_transition`, keyed by label - and the tool reads the kernel live through a `.tick()` name collision |
| `Sequencer::set_exact_tempo` | an engine option for the score's written tempo; the default is retail's rounded vsync budget (`FUN_80061954`) |
| `MenuRuntime::open_scene_inn`, `open_inn` | deleted with the whole prompt (`InnSession`, the two menu states, `SceneHost::scene_inn_cost`): retail has no inn screen, a stay is the innkeeper's field-VM record ([`inn.md`](../../subsystems/inn.md)), and only tests opened it |
| `World::set_hub_equip_mode` | `_DAT_8007BB9C` feeds the equip sub-panel under the entry-list painter (record `7`), which no descriptor on the disc installs ([painter selection](clusters-world-battle-menu.md#what-still-chooses-which-painter-runs)) |
| `ChainArm::clears_0d`, `CasterSlot::ra_seru_missing` | analysis defects, fixed: a `const fn` builder inside a `const` table, and a literal through `use ...::CasterSlot as SpellCasterSlot` |

| `BakaUi::player_char` | deleted: nothing wrote it, so the play page's minigame JSON named Vahn for every fighter, and no page script read the key; the duel draws its fighters from the engine's own scene surface |
| `PlayWindowApp::persist_cards` | the headless window's opt-in; the play window writes cards whenever persistence is not disabled |
| `StaticQuestWorld::pack_bosses`, `pack_formations` | a quest-test double; `World` answers the same trait from the loaded pack |
| `SeqChannel::alt_start`, `loop_marker`, `repeat_target`, `chain_channel` | the libsnd channel mirror `decode_event` / `track_end` read in `note-trace` only; BGM plays through `Sequencer`, which holds a `SeqChannel` for its volume slide alone |
## The standard actor tick on `World::actors`

`World::tick_actor_physics_with` runs the port of the part tick `FUN_80021DF4`
(`vm::actor_tick::tick_actor`) over the actor pool, and the tool lists about
twenty of its inputs as read and never written: the spline, range, SFX, zoom
and visibility words of `ActorPhysics`, `ListenerState::force_mono`, and
behind its `MoveVmKick` event `MoveBufferState::cursor_requested`,
`phase_rate` and the three buffer roots (`set_move_buffer_alt_root`,
`set_move2_buffer_root`). None is owed a wire, for one reason:

- Retail runs `FUN_80021DF4` on the nodes whose handler it is, the move-VM
  parts. The port's parts are `World::ambient`'s and the summon scenes', and
  they tick through `tick_ambient_part`, which is that routine's live port.
- The pool this pass walks holds battle seats, field slot actors and clones.
  No session gives one a dispatch byte (`Actor::set_physics_dispatch` has no
  caller outside tests), so each takes the default arm on zero inputs, and no
  session writes `+0x56`, so no pass raises `MoveVmKick` and the clip cursor
  behind it never steps. The pass's events (`MoveVmGlobals::last_tick_events`)
  have no reader.
- The third bank needs no wire on its own account either:
  `set_move2_buffer_root` mirrors `_DAT_8007B840`, the type-`0x0B` bank
  `FUN_800204F8` picks for clip ids `>= 0x400`, and no scene asset table on the
  disc carries a type-`0x0B` descriptor (the tuple census in
  `scene-formats::scene_asset_table`), while every observed state reads the
  base as zero ([`mdt.md`](../../formats/mdt.md)).

What the pass still does to a pool actor is drain `+0x54` and clamp the two
envelopes, which a field clone's fade reads. Field clips bind through the
field animation layer, not through this cursor.

## State a scene change carries

The same shape from the other side: a field the old scene wrote that the
new one reads before writing. Retail re-allocates its actor lists, the scene
control block and the player on a load, so their words start clean; the
engine keeps one `World`, so every such field needs an explicit reset at the
retail seat. `SceneHost::load_scene` and `enter_field_scene` are the two
seats, and the MAN loader's sweep is `World::man_load_actor_reset`. A fight is
the same shape between two battles: `battle_second_fight_resets` (engine-core)
ends one fight by a flee and by a win, enters a second, and holds every
`BattleState` field to a fresh first entry's, each allowed difference named.

| Field | Retail reset | What a player saw |
|---|---|---|
| `CameraRig::register_ramps`, `registers` | the MAN loader's sweep of `FUN_80037018` nodes (`0x8003B414`); the zone query rewrites the four registers (`FUN_801DBC20`) | after Ratayu, the next scene landed on its projection ramp's last `H` |
| `CameraRig::scene_offset` | the control-block reset's `sh zero,0x4a` (`0x8003A0D4`) | a scene with no `4C 49` eased the fog toward the last scene's offset |
| `CameraRig::offset_ease` | `0`, the MAN load's store (`0x8003B4B0`) over the field initialiser's `0x3C` | the same, from the accumulator's side |
| `FieldVmState::object_glide_legs` | object actors re-spawn with the bind list | a leg in flight walked the next scene's object of the same record and cleared its halt |
| `FieldNpcState::tilts` | the actor's own `+0x24` / `+0x28` | a `juui1` tilt drew on the next scene's NPC in that slot |
| `FieldLocomotion::eased_mirror_y` | the fresh player (`0x801D6D68`) carries no `+0x8E` mirror | a lift cut short by a door held the player's height in every later scene |
| `FieldTerrain::floor_ladder_ramps`, `CameraRig::offset_ramps` | the MAN loader's inlined pool reset on an ordinary scene change (`0x8003B854..0x8003B898`, a copy of `FUN_8003CDA8` that respawns the driver) | a floor-rung or timed `4C 49` ramp running at the door wrote on into the next scene |
| `BattleState` context mirrors (`BattleState::reset_context_mirrors`) | battle init zeroes the whole battle block, context included (`0x80055F14..0x80055F24`) | a second fight priced its first hit with the last strike's guard ramp and held its first prompt a pass on the last glide gate |
| `BattleState::frame_cost_ring` | the frame driver's ring is the one global history field frames rewrite (`FUN_80016B6C`) | a second fight opened at step `3` on the first one's battle costs |
| `CameraRig::offset_ease` on a fight's return | the MAN load's store (`0x8003B4B0`) runs on this entry too, so the return from a fight opens at `0` | the field came back from a fight on whatever the ease had reached during it |
| `AmbientFxState::pending_game_ticks` through a fight or a minigame | the mode switch re-seeds the lists (`FUN_8001E1B4`) and the return brings the parked pool back whole (`0x8001E308`): the parts stand still | the first field frame after a fight ran up to 600 of the parts' passes at once, `rand()` ops included |
| A minigame's return (`World::minigame_return_warp`) | MAIN INIT's warp arm, the same field-back load a fight's end makes (`World::seat_warp_field_return`) | a cabinet left by Start put the player straight back under the pad on a fully lit field |
| `FieldTerrain::step_tile` | the entry installer `FUN_8003AB2C` retires the region reader's actor, spawns a fresh one (`0x8003ABAC`) and zeroes its tile cache `+0x8E` / `+0x8F` (`sh zero,0x8e` at `0x8003ACFC`) | an arrival one tile from the last scene's last sampled tile could count as a region step |

The rows are found by diffing two worlds that should agree: the same save
entered fresh and entered after a detour (another scene, the world map, a
fight, a party wipe and a title Continue), each field's `Debug` output
compared once its hash maps are sorted and the world RNG is pinned at the
last entry. Most of what such a diff reports is not a leak: the actor tick's
two-vsync phase, RNG-driven particles, per-frame output buffers, and queues a
headless run never drains. Two carries are retail's too. The world-map
controller (`WorldMapState::ctrl`) outlives the overworld by design
(`World::enter_world_map` keeps its camera). Row 0 of the object-effect table
keeps the battle setup's re-seed (`FUN_80055B6C`, `0x80055DDC..0x80055DF8`)
after a fight, since only the boot init and a scene's own prescript write it.
The region reader's cache has a sentinel
the port does not model: a cache of `(0xFF, 0xFF)` takes the step body on
the first sample (`0x801D9EC4..0x801D9ECC`), and no writer of that value has
been found.

`CameraRig::script_focus` (op `4C CF`, `_DAT_8007B628` / `_DAT_8007B62A`)
has no reset on any scene change, and needs none. Its one carrier is `uru`:
`P1[0]`'s per-frame region test pins a focus axis while the player stands in
a bridge box and writes `4C CF 00 00` outside them. The two walk-on exits
inside a box, `P2[29]` (to `urudre1`) and `P2[33]` (to `urudre2`), each run
`4C CF 00 00` on their straight-line opening (`+0x4E`, `+0x4C`) before their
`0x3F`, so the pin is gone before the door. A PCSX-Redux run from
`uru_field_run` seated on tile `(111, 38)` reads the pin `(14272, 0)` until
`P2[29]` spawns and `(0, 0)` once it reaches the op
(`autorun_uru_exit_probe.lua` with `LEGAIA_SEAT_X` / `LEGAIA_SEAT_Z`). The
port runs the same records, so it clears at the same op
([settled](../../reference/re-settled-threads/field.md)).

## Host hooks nothing implements

The same shape hides behind a trait: a VM step calls a host hook whose default
body does nothing, and no engine host overrides it. The call is live and the
retail behaviour is not. A row settles on whether a shipped script reaches the
hook, which `asset field-op-census --only '<op>'` answers for the field VM.

| Hook | Op | Verdict |
|---|---|---|
| `BattleActionHost::first_monster_id` | victory arm | wired: the Songi pose seats (above) |
| `FieldSceneHost::set_door_of_light_destination` | `4C 88` | no clean carrier on the disc; the Door of Light reads the region record's triple |
| `FieldSceneHost::bgm_swap_pending` | `4C C9` | no clean carrier |
| `FieldCameraMotionHost::op4c_ne_sub7_ramp_73ee4` | `4C E7` | no clean carrier |
| `FieldActorSpawnHost::hsv_grade_resident_meshes` | `4C E6` | the prologue palette mode draws the same pixels (`primitive_colour_grade`'s `REPLACED-BY`) |
| `FieldTerrainHost::refresh_collision_y` | `4C DA` | the player's `CC F8 DA` is routed to the player stand-in and snapped there; a placement's Y is re-sampled by the per-tick height arm (`tick_field_npc_heights`) |
| `FieldSceneHost::reset_party_pack_load_state` | `4C E9` | replaced: `opurud` carries one; clearing `_DAT_8007B9C4` forces the party pack's reload, and the port has no load gate, so every scene entry runs the swap ([a hook left on its trait default](trait-default-hooks.md)) |

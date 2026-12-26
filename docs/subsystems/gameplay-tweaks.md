# Gameplay tweaks: patcher features in the engine

The disc patcher ([`randomizer.md`](../tooling/randomizer.md)) proves a change against retail: it runs on the original game, on a console or an emulator. A change that is a fix or a gameplay option rather than new disc content is expected to graduate into an engine switch, so a player of the port gets it without patching a disc. This page sorts every patcher feature into one of three classes, and documents the switches the engine carries.

## Two ways a patcher feature reaches the engine

The engine reads its game data from whatever disc it is given, and it never executes the game's MIPS code. That splits the patcher in two:

- **Data edits reach the engine on their own.** A randomized drop table, a re-priced shop, a rescaled monster record or a re-routed door is bytes in `PROT.DAT` or `SCUS_942.54`, and the engine parses those bytes at boot or scene entry. A disc patched this way plays patched in the port too.
- **Code hooks do not.** A hook is MIPS spliced into the executable or an overlay. The engine runs its own Rust ports of those routines, so a hook's behaviour exists in the port only when the port implements it. The one hook whose data the engine reads is Seru trading, whose offer configuration block the engine parses out of the patched `SCUS_942.54` (`World::install_seru_trade_config`).

A switch below therefore stacks with a patched disc: the engine's EXP rate multiplies a disc already patched with `--exp-scale`.

## Classification

Classes:

- **(a) Cannot occur in the port** - a retail defect the patcher repairs and the port cannot reproduce, because the structure the defect lives in does not exist in the port. No switch.
- **(b) Engine switch** - a fix or a gameplay option that belongs in the engine. Either carried (the switches below) or open (ranked under [Open](#open)).
- **(c) Patcher only** - disc-content randomizers, content mods and per-record edits. Their output is a disc, the engine plays it as data, and an engine switch would be a second implementation of the same edit.

| Patcher feature | Class | Engine side |
|---|---|---|
| `--approach-softlock-fix` | (a) | The approach drive does not depend on a live clip, so the freeze in state `0x19` cannot happen ([battle-action-exit-gates](battle-action-exit-gates.md)). |
| `--conkram-freeze-fix` | (a) | Move-VM op `0x3C`'s keyframe pose is a `Vec` sized from its count, not a heap block; there is no failed allocation to copy through (`engine-vm` `move_vm::dispatch`). |
| Charm softlock fix (`charm_fix`, ships with `--enemy-ally`) | (a) | The victory arm keeps the acting slot only when it is a living party slot (`victory_pose_fixup`, `engine-battle-vm` `battle_action::done`); the patch mirrors that invariant. |
| Arts name fix (ZetaPhoenix, ships with `--super-arts-pack`) | (a) | The banner is centred on the name the port draws, measured each time (`engine-ui` `battle_name_banner`), so no old width can remain. |
| `--shiny-seru` | (b) carried | `WorldToggles::shiny_seru`. |
| `--flee-exp` | (b) carried | `WorldToggles::flee_exp`. |
| `--exp-scale` | (b) carried | `WorldToggles::exp_rate_permille`. |
| `--gold-scale` | (b) carried | `WorldToggles::gold_rate_permille`. |
| `--fortress-encounter-fix` | (b) carried | `WorldToggles::fortress_encounter_fix`. |
| `--jewel-fix` | (b) carried | `WorldToggles::jewel_fix`. |
| (no patcher flag) state-`0x51` HP-readout park | (b) carried | `WorldToggles::hp_readout_guard`; the patcher has no fix for this freeze. |
| (no patcher flag) a Stoned monster that stays small after Iota | (b) carried | `WorldToggles::stone_scale_fix`; the patcher has no fix for this oversight. |
| (no patcher flag) the Bio Castle's west-only door | (b) carried | `WorldToggles::bio_castle_approach`, an enhancement: the patcher does not move the door. |
| (no patcher flag) Tetsu spar fought before the measuring | (b) carried | `WorldToggles::tetsu_spar_fix`; the patcher has no fix for this softlock. |
| (no patcher flag) the Point Card / Lippian Flute aimed at an ally | (b) carried | `WorldToggles::enemy_item_cursor_fix`; the patcher has no fix for this softlock. |
| (no patcher flag) Equip preview clipping current HP / MP | (a) | The candidate preview runs on a copy of the record (`engine-menus` `aggregated_menu_block`), so hovering never lowers a current value ([glitch page](../reference/glitches/items-and-equipment.md#hovering-an-equip-candidate-clips-current-hp-or-mp)). |
| `--equipment-drops` | (b) carried | `WorldToggles::bonus_drop`. |
| `--spirit-ap`, `--damage-ap` | (b) carried | `WorldToggles::spirit_ap`, `damage_ap`. |
| `--seru-catch-rate` | (b) carried | `WorldToggles::seru_catch_pct`. |
| `--enemy-attack-count` | (b) carried | `WorldToggles::enemy_attack_permille`. |
| `--enemy-stat-scale` | (b) carried, uniform form | `WorldToggles::enemy_stat_permille`; the per-stat and `regular:` / `boss:` split forms are open. |
| `--enemy-hp-bar` | (b) open | Needs a HUD draw over each monster. |
| `--enemy-ally` | (b) open | Needs a monster seated on the party's side through the round scheduler. |
| `--seru-trade` | (b) open | Runs today only on a disc patched with the config; a switch needs an engine-side config source. |
| `--show-super-arts` | (b) open | A move-list row source for performed Super Arts. |
| `--oscillating-ap` | (b) open | A per-battle mechanic over the arts AP cost. |
| `--drops`, `--chests`, `--steals`, `--shops`, `--casino`, `--encounters` (with `--encounter-scope`, the solo-strong pass) | (c) | Disc tables the engine parses. |
| `--doors`, house doors, map doors, `--rename-location` | (c) | Scene MAN and place-name data. |
| `--monster-stats`, `--move-power`, `--element-affinity`, `--spell-cost`, `--equip-bonus`, `--equip-mask`, `--weapon-specialty`, `--swing-cost`, `--equip-owner` | (c) | Randomized or hand-set records the engine reads. |
| `--arts`, `--arts-power`, `--super-art-power`, `--arts-ap-grant`, `--arts-ap-cost` | (c) | Per-art record edits. |
| `--fishing-price`, `--earth-egg-price` | (c) | Script and table literals the engine reads. |
| `--starting-items` and the starting-bag toggles, `--start-with`, `--all-warps`, `--starting-level` | (c) | New-game template and opening-scene script edits. The New Game rules screen offers them for a run ([`run-rules.md`](run-rules.md#the-start-of-the-run)). |
| `--unused-enemies`, `--unused-items`, `--custom-items` | (c) | Content the disc carries or gains. |
| `--super-arts-pack`, `--delilas-challenge`, `--delilas-party` and its `--delilas-*` modes | (c) | Content mods: new arts, a course, a party swap. |
| Texture replacement, custom monster models, translation packs | (c) | Asset and text replacement. |

## The carried switches

Each switch is one field of `legaia_engine_session::session_switches::GameplayTweaks`, which both play hosts carry whole: the native window takes it at launch (`LaunchFidelity::tweaks`, from the launcher's *Gameplay tweaks* rows or the `play-window` flags), the browser play page at any time (`PageToggles::tweaks`, its *Gameplay tweaks* panel). `SessionSwitches::apply` writes it onto `WorldToggles`, except in retail-faithful mode, where `WorldToggles::pin_retail` holds every switch at retail's value.

| Switch | `play-window` flag | Default | Retail mode |
|---|---|---|---|
| Shiny Seru | `--no-shiny-seru` | on | off |
| Run-away EXP | `--flee-exp` | off | off |
| EXP rate | `--exp-rate MULT` (`0.1..=5`) | `1x` | `1x` |
| Gold rate | `--gold-rate MULT` (`0.1..=5`) | `1x` | `1x` |
| Fortress battles fix | `--no-fortress-encounter-fix` | on | off |
| Tetsu spar order fix | `--no-tetsu-spar-fix` | on | off |
| Enemy items aim at enemies | `--no-enemy-item-cursor-fix` | on | off |
| Boss casts respect jewels | `--jewel-fix` | off | off |
| Battle freeze guard | `--no-hp-readout-guard` | on | off |
| Stoned foes keep their size | `--no-stone-scale-fix` | on | off |
| Bio Castle approach | `--no-bio-castle-approach` | on | off |
| Heal numerals | `--heal-numerals` | off | off |
| Bonus equipment drops | `--equipment-drops` | off | off |
| Save anywhere | `--save-anywhere` | off | off |
| Action movement | `--action-movement` | off | off |
| Enemy strength | `--enemy-stat-scale MULT` (`0.1..=5`) | `1x` | `1x` |
| Enemy attack count | `--enemy-attack-count MULT` (`0.1..=5`) | `1x` | `1x` |
| Spirit AP | `--spirit-ap AP` (`-100..=100`) | `32` | `32` |
| AP from damage | `--damage-ap AP` (`-200..=200`) | `100` | `100` |
| Seru catch rate | `--seru-catch-rate PCT` | each Seru's own | each Seru's own |

Eight of the rows are settings of a run as well: smarter monsters and the seven sliders. For those the value here is the one a new game starts with; a run in play has its own, which the rows then show and change ([run rules](run-rules.md#one-value-for-each-setting)). The other switches belong to the player's settings alone.

The launcher groups the toggles under *Gameplay tweaks* and the sliders (the EXP rate with them) under *Battle tuning*; the play page has a panel for each. A slider cycles a fixed step list that starts at retail (`GameplayTweaks::SPIRIT_AP_STEPS` and its siblings); the flags take any value in range.

The five fixes default on because they change nothing in a game that the defect does not affect: the Fortress fix changes nothing on a save without the stale flag, the Tetsu fix changes nothing in a game that sparred after the measuring, the enemy-item cursor fix changes nothing for a player who never steps the Point Card or the Lippian Flute off the monster row, the readout guard is an identity while retail's readout invariant holds, and the fix for Stoned monsters changes nothing on an Iota cast with no Stoned monster. Shiny Seru keeps the default it was introduced with. The jewel fix, run-away EXP and the EXP rate change the game's balance and default to retail.

### Shiny Seru

At each formation battle entry, after the monster stats are seeded, the engine rolls `SeruState::shiny_chance_pct` (2%): on a hit one capturable monster gets +35% HP / ATK / DEF / SPD, and capturing it marks the learned spell shiny, whose casts deal +35% damage (`World::roll_shiny_enemy`, `seru_learning`). The roll is the patcher hook's rule.

Off, the roll is skipped whole, including its `rand()` draw. Retail has no shiny roll, so the draw it took moved every later battle-entry roll in the shared stream (the formation advantage first) off retail's position. Before the switch existed the roll was unconditional, so retail-faithful mode carried that draw.

### Run-away EXP

On a successful escape, by any path (the Run command, an escape item or spell), the engine sums the listed EXP of every monster in the fled formation, at the EXP rate, and banks `FLEE_EXP_PCT` (5%) of it into each party member's cumulative XP (`World::bank_flee_exp`, called from the escape arm of `begin_battle_end_sequence`). It is banked, as the hook banks it: the XP total moves, no level-up runs, and the next won battle's level check crosses whatever threshold the total reached. Each total saturates at `9,999,999`. A special battle (`_DAT_8007BAC0 != 0`) banks nothing, as its win pays nothing.

The hook runs in the action SM's escape teardown (state `0x66`); the engine grants at the end-sequence arm where every escape path meets, so an escape through an item or a spell pays too.

### EXP rate

Each monster record's base EXP is scaled before the victory sum (`apply_battle_loot`) with the patcher's `--exp-scale` arithmetic (`scale_exp_permille`): round half up, a zero reward stays zero, a non-zero one clamps to `1..=65535`. The retail 3/4 scale and the per-member ceiling split then run on the scaled sum unchanged. Run-away EXP sums the scaled values too, as the patch makes the hook read the scaled record field.

### Gold rate

Each monster record's base gold is scaled before the victory sum takes its `>> 1` (`apply_battle_loot`), with the patcher's `--gold-scale` arithmetic (`scale_gold_permille`, the EXP rule on the gold halfword): round half up, zero stays zero, a non-zero reward clamps to `1..=65535`. The Golden Book's +25%, the final halving and the special-battle zeroing then run on the scaled sum unchanged, so the engine pays what a disc patched with `--gold-scale` pays. At `1x` the payout, the purse and the `rand()` stream are the unscaled engine's. A pack's gold multiplier applies on top.

The play page takes both rates from its URL for one visit, in the native flags' grammar (`?exp-rate=2`, `?gold-rate=1.5x`; `GameplayTweaks::parse_rate`): `set_rate_session` makes it the starting value without storing it, as a `play-window` launch flag does, and its selector shows it until the player picks another rate, which is remembered.

### Fortress battles fix

The encounter condition walk (`FUN_801D9E1C`, `RegionEncounterTable::select_group`) asks `World::encounter_condition_flag_test` instead of the raw flag bank. In `deroa` and `chitei2` that answers system flag `0x15` as clear, so the walk falls past the Floating Castle's copied "no battles" group to the group retail reaches on a healthy save. The castle `taiku` still reads the flag, so its last-minute quiet window stays. The defect and the scenes are traced in [field-oddities](../reference/glitches/field-oddities.md#no-encounters-in-jettes-absolute-fortress). The patch reaches the same walk by rewriting group 0 into a duplicate of group 1; the engine reaches it without touching the table.

### Tetsu spar order fix

A field script's system-flag test asks `World::script_system_flag_test` instead of the raw flag bank. In `town01` that answers flag `0x20C` (the spar counts) as set once `0x20B` (the spar was fought) and `0x227` (the measuring is done) both are, so a spar fought before the measuring lets Tetsu's next "Nothing in particular" start the hunters' return. Retail raises `0x20C` only on a spar's return after the measuring, and nothing raises it later: the player who spars first can never leave Rim Elm ([field-sequence-breaks](../reference/glitches/field-sequence-breaks.md#sparring-with-tetsu-before-the-measuring)). The bank itself is left as retail wrote it, so a save loads the same into either mode, and a game in retail's order reads the flag the fix would answer anyway.

### Enemy items aim at enemies

The battle Item window's single-enemy picker, which serves the Point Card and the Lippian Flute, moves over the monsters only and accepts only a living monster (`InventoryUseSession::step_target_cursor`, `target_on_effect_side`). Retail's picker (state `0x5B` of `FUN_801D0748`) builds its target ring around the acting member's stored target before it checks that the target is a monster (`0x801D18F8` against `0x801D1918..0x801D1950`), so an ally whom that member last healed is one step Left of the first monster and can be confirmed. A Point Card used there writes the ally’s HP without updating the readout, and the action stops in state `0x51`; the flute leaves the ally at 0 HP ([items-and-equipment](../reference/glitches/items-and-equipment.md#enemy-items-aimed-at-an-ally)).

Off, the engine runs retail's picker (`World::retail_enemy_item_input`, the ring in `BattleState::item_enemy_ring`), and the Point Card does not update the readout, so with the battle freeze guard off too the fight freezes as in retail.

### Boss casts respect jewels

The capture-class boss casts whose modules call the resist-bypass wrapper `FUN_801DD6B4` (Guilty Cross, Bloody Horns, Terio Punch, Bull Charge, Blazing Slash, Megaton Press, Plasma Strike) roll through the respecting wrapper `FUN_801DD4B0` instead (`enemy_move_predamage`, `casting/predamage.rs`).

That is what the patch's `jal` retarget does, and it swaps the whole roll, not only the finisher's resist flag: the two wrappers roll different attacker and defender terms ([battle-formulas](battle-formulas.md#capture-class-wrappers---fun_801dd4b0--fun_801dd6b4)). `FUN_801DD4B0` reads the caster's INT `+0x168` with two draws and folds the defender's UDF / LDF at `>> 4`; `FUN_801DD6B4` reads ATK `+0x158` with one draw and folds them at `>> 1` (see `ghidra/scripts/funcs/overlay_battle_action_801dd4b0.txt` and `..._801dd6b4.txt`). A fixed cast's damage therefore moves even against a defender with no guard.

### Battle freeze guard

Before each frame of the HP-readout ramp (`World::tick_battle_hp_bars`, retail `FUN_80047430`), a party slot whose readout differs from its resting value while its pending accumulator is zero gets the difference re-seeded into the accumulator.

The resting value is live HP less the melee combo total still banked on the slot (`actor[+0x00]`): `FUN_801EC3E4` adds each hit to both the bank and the readout accumulator (`0x801EDB34..0x801EDB58`) but writes live HP once, at the combo's end (`0x801EEA10..0x801EEA3C`), so mid-combo retail's readout sits below live HP with nothing pending. Re-seeding restores `display - pending == live - banked`, the ramp counts the readout to rest, and state `0x51`'s settle check opens.

Retail re-syncs only on a poison or regen tick (`FUN_801E752C`); without one, every party-targeted action parks in `0x51` for good ([battle-action-exit-gates](battle-action-exit-gates.md#softlock-class-the-absorbing-readout)). Monster slots are untouched: their readout settles in one frame and the gate never waits on it. Measured against live HP alone, the guard would count the readout back up between a multi-hit attack's hits, so it would roll down, up and down again.

The guard also caps the accumulator at the figure the readout shows. Retail's melee seed caps it there (`0x801EDB70`); its cast appliers clamp the damage against live HP and add the whole of it (Doomsday, PROT 0965: `0x801F77D8..0x801F7814`). A lethal cast on a character whose readout is already below live HP therefore counts the halfword past zero, and the bar shows `65529`. No monster can cause this with its own casts, but it can happen in a fight that gives a cast to another caster. Live HP cannot go below zero in either mode, so the menu, a save or a revive is not affected.

### Stoned foes keep their size

Iota's arm 9 shrinks every monster of the row, its render node scale `+0x72` falling `4 * scalar * step` a pass to zero, and arm `0xA`'s hit stands each struck seat back at `0x1000`. That hit loop skips a Stoned seat whole (`andi 4` at `0x801F7BD4` in PROT 0921), and the exit arm `0xB` restores each seat's saved trio, facing, body radius `+0x58` and size byte `+0x1F` (`0x801F7F40..0x801F7F98`) but no scale. In retail a monster that was Stoned when Iota was cast stays drawn at the scale the sweep left it on, a sliver, until something else rescales its node.

The switch makes the exit's restore stand every row seat back at unity scale (`World::apply_iota_writes`, through `ra_seru_row_restore`). A seat the hit already rescaled is unchanged, so a cast on a row with no Stoned monster plays the same either way. The summon walk's shadow runs the retail mode and compares the Stoned seat's scale against retail's on that pass.

### Bonus equipment drops

Once per won battle, right after the normal drop grant, the engine rolls `rand() % 100 < 5` and on a hit `rand() % pool_len` picks one id that goes straight into the bag, silently, as the hook grants it (`World::roll_bonus_equipment_drop`, called from `apply_battle_loot`). The hook joins the reward routine at `0x8004F610`, which the no-reward arm reaches too (`0x8004F488` to `0x8004F570` to `0x8004F5A0` to `0x8004F610`, see `ghidra/scripts/funcs/8004e568.txt`), so a special battle rolls it as on a patched disc. The pool is every weapon, armour and accessory the curated gamedata names whose name resolves in the disc's item-name table (`Database::equipment_pool_by_name`), the one join the patcher embeds too; the disc-gated `bonus_drop_pool_disc` test pins the two pools equal.

### Save anywhere

Retail's pause menu offers Save only where the scene's MAN header raises the save-allow bit (`_DAT_8007B6A8`, the three kingdom world maps); a save point reaches the save screen through its own script. On, the gate the menu samples at open (`BootSession::open_field_menu`) is the scene's bit OR the switch, so the Save row works in every scene the menu opens in. The scene's bit itself (`PartyState::scene_save_allowed`) is untouched, because the follow camera and the world-map locomotion read it too. The switch has no patcher counterpart; it is a port enhancement.

### Action movement

The platformer field controller (`legaia_engine_field::action_movement`) in place of the retail walk and its settle: jump, double jump, dash and momentum ([field-locomotion](field-locomotion.md#action-movement-enhancement)). Like the save-anywhere switch it has no patcher counterpart; it rides `GameplayTweaks` because that is the one value both hosts carry whole. The launcher lists it under *Play*, beside free-angle movement.

### Battle tuning

Each slider is one scale at the reader the patcher's data or code edit changes, with the patcher's arithmetic:

| Slider | Reader | Arithmetic |
|---|---|---|
| Enemy strength | `World::enter_battle_from_formation` (and the escape roll's INT, the Seru side-effect stager's record compare) via `scale_monster_def` | The record's HP, MP, ATK, UDF, LDF, INT and SPD, before the loader's boost re-derives the installed block, by `scale_stat_permille` (round half up, zero stays zero, otherwise `1..=65535`). AGL, EXP, gold and drops are untouched. |
| Enemy attack count | `World::arm_monster_strike_budget` | Each attack entry's AGL price by `scale_attack_cost` against the record's AGL: the sentinel, free and retail-unaffordable entries stay; otherwise `round(cost / multiplier)` held to `1..=min(AGL, 0xFE)`, so an attacker keeps one strike. |
| Spirit AP | `done_cleanup` (the Done band's accrual) and `spirit_arts_entry` (state `0x46`'s plate target), through `BattleActionHost::spirit_turn_ap` | The `0x20` replaced. Positive keeps retail's AP-Boost arms (`+ap/4`, `+ap/10`) and its cap; negative subtracts with a floor at zero and the arms inert, as the patch rewrites them. |
| AP from damage | `World::accrue_spirit_gauge` via `spirit_gauge_fill_scaled` | `pct = over * scale / max_hp`, floored at `1`; zero grants nothing (the patch drops the floor too); negative subtracts with a floor at zero and the bonuses inert. `100` calls the retail kernel. |
| Seru catch rate | `World::roll_seru_absorb` | One flat percent in place of the record's `+0x3F`, on capturable records only; the Magic Boost bonus still adds on top. |

Tetsu (monster `79`, the unwinnable sparring partner) is not affected by either enemy slider, as in the patcher. The patch scales the stored record, and the engine scales the value when it is read. The numbers in a fight are the same, but nothing on the disc or in a save changes.

## Verification

Each switch has a disc-free test that it changes behaviour when on and that its retail value is the unmodified path:

| Test | Crate |
|---|---|
| `shiny_toggle_off_takes_no_battle_entry_draw`, `flee_exp_banks_a_share_of_the_fled_formation`, `exp_rate_scales_the_victory_payout`, `fortress_fix_skips_the_stale_castle_group`, `hp_readout_guard_releases_the_absorbing_readout`, `hp_readout_guard_holds_a_readout_ahead_of_a_banked_combo` (`world::tests::gameplay_tweaks`) | `engine-core` |
| `jewel_fix_makes_a_bypass_cast_respect_the_resist_ladder` (`casting::capture_bypass_tests`) | `engine-core` |
| `damage_ap_scales_the_hit_charge`, `enemy_attack_count_scales_the_strike_budget`, `enemy_stat_scale_scales_the_seated_monster`, `bonus_drop_grants_equipment_and_retail_draws_nothing` (`world::tests::gameplay_tweaks`), `the_catch_rate_setting_replaces_the_records_chance` (`world::tests::seru_absorb`), `enemy_scales_match_the_patcher_arithmetic` (`world_toggles`) | `engine-core` |
| `done_cleanup_pays_the_spirit_ap_setting` (`battle_action::tests::done`), `scaled_fill_is_retail_at_100_and_follows_the_patch_elsewhere` (`battle_formulas`) | `engine-battle-vm` |
| `engine_bonus_pool_is_the_patchers` (disc-gated) | `parity` |
| `retail_masks_every_tweak`, `tweak_defaults_are_the_engine_defaults_and_rates_cycle` (`session_switches`); `save_anywhere_lifts_the_scene_gate_and_retail_holds_it_off` (disc-gated, `tests/save_gate_field_menu.rs`) | `engine-session` |
| `gameplay_tweak_rows_ride_the_args` (`launcher`), `no_subcommand_parses_and_play_args_reach_play_window` (`launcher_window`) | `engine-shell` |
| `gameplay_tweaks_start_at_the_engine_defaults`, `the_page_sliders_offer_the_engine_steps` (`play_toggles`) | `web-play` |
| `switched_off_the_walk_is_the_retail_walk`, `switched_on_the_stream_takes_the_action_model` (`tests/field_action_movement.rs`) | `engine-core` |

Tier 3 of the [host-drift gate](../tooling/host-drift.md) requires both hosts' switch sites to pass the `tweaks` field, and the host frame trace includes the tweaks, so a switch that is set on only one host shows up as a difference.

## Open

In order of how much engine work each needs:

1. **The split stat scale** - `--enemy-stat-scale`'s per-stat and `regular:` / `boss:` forms, over the patcher's monster classes.
2. **Seru trading without a patched disc** - an engine-built `SeruTradeConfig` in place of the one parsed from the executable.
3. **Enemy HP bars** - a battle-HUD draw over each living monster, on both hosts.
4. **Super Arts on the move list** and **oscillating AP** - battle-menu row sources.
5. **Enemy ally (charm)** - a monster acting on the party's side through the round scheduler, with the victory fixup already in place.

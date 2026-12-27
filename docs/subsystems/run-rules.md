# Run rules: game modes and twists for a whole run

Run rules are the port's run-wide twists: a difficulty preset, rules for the party, a head start, New Game+, ironman, an in-engine randomizer and a Boss Rush mode. A player picks them on the New Game rules screen between the title's NEW GAME and the opening, on both play hosts, and a run's saves carry them. None of them exists in the original game. The default rules are the retail game, and every engine reader folds a rule in as an identity at that default, so a run with no rules plays bit-identically to one before run rules existed and writes byte-identical saves.

| Piece | Where |
|---|---|
| Rule model, presets, New Game+ curve, Boss Rush run, rules screen session, save body | `crates/engine-run-rules` (`legaia_engine_run_rules`), `World`-free |
| Randomizer planners and safety lists, shared with the disc patcher | `crates/randomizer` (`legaia_randomizer`) |
| The `World` side: knob readers, New Game+ carry, randomizer overrides, ironman, Boss Rush stages | `engine-core` `world::run_rules`, `world::run_rules_boss_rush` |
| The hosts' shared half: rules screen, run start, Boss Rush driver | `engine-session` `run_rules` |
| Card rules for ironman (one save per run, erase, autosave) | `engine-menu-runtime` `card_write` |
| Screens | `engine-ui` `run_rules_screen`, projected by `engine-screens` `run_rules` |
| Save block | `LGXF` in an LGSF file, the engine-ext tail's fourth segment in a card block |
| Replay row | `set = "run_rules"` in j-replay-v1 |

## The rules

`RunRules` holds a mode (`story` or `boss_rush`), a `Difficulty`, the party's rules (`PartyRules`), what the New Game starts with (`StartRules`), and three optional rules: `ng_plus`, `ironman`, `randomizer`. `RunRules::default()` is the retail game; `RunRules::is_retail` answers whether nothing is to be carried or saved.

The rules sit on `World::run_rules`. A host stages them before New Game (`World::stage_run`); `World::begin_new_game` takes the staged run (the host's [starting values](#one-value-for-each-setting) when nothing is staged, which are retail unless the player has set them), and `begin_new_game_seeded` folds in the New Game+ carry and the randomizer's starting gear after the starting party and bag are seeded. A save load restores the rules from the save's block, and a save without one plays retail rules.

## Difficulty presets

A preset is a bundle of scales and gates (`Knobs`), each `1000` permille at the original game's value. Four of the scales and the *Smarter monsters* gate are also rows of the options ([below](#one-value-for-each-setting)); there is one value of each.

| Knob | Easy | Normal | Hard | Nightmare | Reader |
|---|---|---|---|---|---|
| Enemy stats | `0.75x` | `1x` | `1.35x` | `1.8x` | `seed_monster_seat_stats` and the escape and side-effect stat reads, through `scale_monster_def` |
| Enemy attack count | `0.75x` | `1x` | `1.25x` | `1.5x` | `arm_monster_strike_budget` |
| EXP | `1.5x` | `1x` | `1x` | `0.9x` | `apply_battle_loot`, the run-away EXP sum |
| Gold | `1.5x` | `1x` | `1x` | `0.8x` | `apply_battle_loot`, on each monster's reward |
| Encounter rate | `0.6x` | `1x` | `1.25x` | `1.5x` | `RegionEncounterTracker::on_step`'s increment |
| Shop prices | `0.8x` | `1x` | `1.25x` | `1.5x` | `try_arm_field_shop`'s price lookup |
| Healing items | `1.5x` | `1x` | `0.75x` | `0.5x` | `use_item`'s HP / MP outcome, held to what the target is missing |
| AP gain | `1.25x` | `1x` | `1x` | `0.75x` | `spirit_turn_ap`, `accrue_spirit_gauge` (a draining setting passes through) |
| Smarter monsters | no | no | yes | yes | the monster target pick, as `--smart-monsters` |
| No escape | no | no | no | yes | `roll_battle_escape`, as the formation's own no-escape byte |

The *Custom* preset is the player's own bundle: its ten knobs are rows of their own, each stepped by Left / Right (`Knobs::step`: `x0.05` up to `x2`, `x0.25` past it, inside `Knobs::BOUNDS`; encounters may go to `x0`, every other scale keeps `x0.1`; the two gates flip). It opens on the knobs of the preset it was reached from, or on the ones last set. A custom run saves its knobs in `RunRules::custom` (a missing field reads as retail's, and a preset's rules carry none, so a save written before *Custom* decodes unchanged). The difficulty tab's help names an active pack's own EXP and gold rates, which apply on top (`engine-screens` `run_rules::pack_rates_note`).

The AI knob is the existing smarter-targeting rule (a single-target attack picks the weakest living member); the monster AI port has no other clean aggression knob. Tetsu, the unwinnable sparring partner, keeps his stats at every preset, as the enemy-strength option pins him.

## One value for each setting

Eight settings exist both as rules of a run and as rows of the options: enemy strength, enemy attack count, the EXP and gold rates, smarter monsters, Spirit AP, AP from damage and the Seru catch rate (`values::RunValues`). Each has one value at a time:

| Situation | Value in force | What the options row shows and changes |
|---|---|---|
| Launcher, title | none yet | the *starting value*, stored with the player's settings |
| A run is in play | the run's own (`RunRules::values`) | the run's own; its saves keep it, the stored settings do not change |
| A scene opened directly (`--scene`, the scene picker) | the starting value | the starting value |

`World::run_values` answers for all three, and every reader goes through it. The New Game rules screen opens on the starting values, and a New Game without the screen takes them as they are. A launch flag (`--exp-rate` and the others) or the page's `?exp-rate=` is a starting value for that session: it reaches the next New Game and no loaded save.

A change during a run goes through `World::set_run_values`. If it moves one of the five difficulty settings off the preset, the run becomes *Custom* and keeps the preset's other scales; if the settings match a preset again, the run is named after it again. The row's help says which preset the run is on and that a change makes it *Custom* (`engine-session` `run_setting_note`). The three party values leave the difficulty alone. *All options back to default* does not touch a run's values.

Some things still apply on top of a value, and the row's help names them: the New Game+ curve on enemy strength, the difficulty's *AP gain* on the two AP amounts, and a pack's own EXP and gold rates, which are content of the pack.

- **Retail-faithful mode** holds the starting values at the original's. A loaded run keeps its own rules there, and its rows show them.
- **Boss Rush** plays under the values in force when it starts. The leaderboard is one table and does not separate difficulties.
- **New Game+** carries the party and the bag, not the rules. The new run's rules come from the rules screen.
- **Multiplayer** has no run to agree on: the shared games are simulated by their own rules, and no battle of the story is played between peers.

### Saves from before the settings were joined

The options used to multiply the rules, and nothing in a save recorded them. Such a save is folded once, when it is loaded (`RunRules::fold`): the scales are multiplied inside `Knobs::BOUNDS`, smarter monsters is on if either was, and an AP amount or a catch rate fills in where the run set none. The run then shows the product and saves it with `RunSave::settled`, so it is never folded again. Each older save folds on its own, whichever is loaded first, and loading one again without saving gives the same values.

The options to fold are the ones the player's settings held at the change. A settings file without the `carried` key and with one of the eight set was written by the older version; reading it copies the eight into `PersistedSwitches::carried`, which no row shows or resets. The launcher passes them to the game as `--carry-tweaks`. Retail-faithful mode neither folds nor marks, since it held the options off before as well.

## Party rules

The *Party* tab's rows are `PartyRules`, each at the original game's value until stepped. A field at that value is not written to a save, and a save without the block plays every one of them at retail.

| Row | Values | Original | Reader |
|---|---|---|---|
| Seru catch rate | each Seru's own, or one flat `0..=100%` | each Seru's own, `1..=80%` | `roll_seru_absorb`, through `World::run_catch_pct` |
| Catch scale | `x0` to `x5` on each Seru's own chance | `x1` | the same |
| Magic growth | `x0.1` to `x10` | `x1` | every spell level check, through `World::run_magic_thresholds` |
| Accessories | `0` to `5` slots for every character | `3` | `World::accessory_slots`, see [below](#accessory-slots) |
| Spirit AP | `-100..=100` | `32` | the Spirit turn's charge, `World::run_spirit_ap` |
| AP from damage | `-200..=200` per full HP bar lost | `100` | both damage-to-AP fills, `World::run_damage_ap` |
| Arts power | `x0.1` to `x5` | `x1` | a landed party hit on an art clip (`> 0x10`), `World::run_scale_art_hit` |

**Seru catch rate** is the patcher's `--seru-catch-rate`: one percent in place of the monster record's `+0x3F`, on capturable records only. The scale multiplies each Seru's own chance (one above zero stays at `1%` or more, and caps at `100%`), and is greyed while a flat chance is set. The Ivory Book's `+30` still adds on top, and the roll still takes its one `rand()` draw.

**Spirit AP** and **AP from damage** are the patcher's `--spirit-ap` and `--damage-ap`, in its ranges. The difficulty's *AP gain* scale multiplies each unless it drains. **Arts power** scales the whole party's Tactical Arts after the damage roll and under the 9999 cap; the patcher's `--arts-power` edits one art's record instead.

**Magic growth** scales how fast a Seru spell levels from being cast. The stored spell experience keeps retail's units and the level thresholds move instead (`threshold / scale`, rounded down, which is the same strict comparison as scaling every cast's worth, with nothing lost to rounding on a one-point heal). Battle casts, the pause menu's heals and a pack's spells all read the scaled table. A cast still raises a spell by one level at most, as `FUN_801E70BC` checks once per summon.

## Accessory slots

A character record holds three accessories ("Goods"), equipment bytes 5 to 7 at `+0x19B..+0x19D`, and the equipment block ends there. The *Accessories* rule gives every character `0` to `5` slots. The fourth and fifth live beside the record (`legaia_save::CharacterRecord::extra_goods`), never in it, and every reader of worn gear goes through the record's shared accessors, which count them:

| Accessor | Readers |
|---|---|
| `worn_gear` | the ability-bit and stat aggregator, the Equip and Status screens, the shop's tail rows, a pack's worn gear |
| `accessories` | the Lost Grail revive, Void Accessories, the Skills page |
| `wears`, `wears_accessory` | the shop's "already worn" mark, the script ops `4C DC` / `4C DE`, the Talisman summons |
| `accessory_position`, `set_worn_slot` | the script take-item fallback (`FUN_800430AC`), every writer |

- **Stacking** follows the original game's own rule: each worn item ORs its passive bit, so a second copy of one adds nothing, whichever slot holds it. A second Lost Grail is a second revive, as in retail.
- **Void Accessories** draws its slot over the run's count (`rand() % 3` at three), with the same number of `rand()` draws; with no slot open it finds nothing.
- **A closed slot hands back what it holds.** `World::close_accessory_slots` runs at the head of `refresh_party_ability_bits`, the pass every equipment writer ends in, and at a New Game and a load: starting gear, a script's `3B`, a New Game+ carry or a loaded save puts nothing out of reach. An item whose stack is already at 99 stays worn until the bag can take it.
- **No story beat needs a worn accessory.** No script on the disc runs the worn-only test `4C DE`; every `4C DC` accepts the bag too; and the only `3B` writes to bytes 5 to 7 empty them, in the epilogue scene `edlast` (`asset field-op-census --only`).

**In a save, the extra accessories are in the bag.** A save has no byte for them either, so the writer puts each one in the save's own bag and notes who wore it in the run block (`RunSave::worn_extra`); the load takes it out again and puts it on before any stat is read. A card with such a save opened in the original game, or in the save editor, therefore shows every accessory: three worn, the rest in the bag. One sold there stays sold. An extra accessory whose stack was full at the save is the one case the block alone holds, and the original game would not show that hundredth copy. A run at three slots writes none of this.

The [Equip screen](field-menu/equip.md#the-equip-screen-at-other-accessory-counts) and the Status page lay themselves out for the count.

## The start of the run

The *Start* tab's rows are `StartRules`: what a New Game has past the original's. A Boss Rush seats and supplies its own party, so the rows are greyed there.

| Row | Values | Original | Patcher option |
|---|---|---|---|
| Starting level | `1..=14` | `1` | `--starting-level` |
| Door of Wind, Incense | `0..=95` in fives | none | `--door-of-wind`, `--incense` |
| All warps open | yes or no | no | `--all-warps` |
| Speed Chain, Chicken Heart, Good Luck Bell | `0..=15` | none | the options of those names |

- **The level** is the patcher's own plan (`legaia_game_tables::starting_level::plan`), read off the same executable: each hero's stats along their growth curve and the middle of the level's experience band. It applies to the template row a member is seeded from (`World::run_starting_record`), so Noa and Gala join at it as well; Terra has no growth curve and keeps her own record. A New Game+ that keeps levels keeps the carried ones.
- **The items** go into the bag after the disc's starting items, ids and order from the shared planner (`legaia_randomizer::starting`). A New Game+ adds them to what it carried.
- **All warps** writes the visited-towns word Door of Wind reads (`0x8008575C`) with every town marked, as the patched seed routine does.

## New Game+

A New Game+ starts a new run from any save on either card port. The rules screen lists every readable save; picking one turns on New Game+ at that save's own cycle plus one, with a carry set (levels, equipment, items, Seru magic, arts, gold, cards), each part switchable.

The carry is lifted by loading the source save into the world (`load_full`, so it carries exactly what a Continue of that save would) and snapshotting the parts (`World::ng_plus_snapshot`); the New Game then resets the world and folds the chosen parts back in (`apply_ng_plus`):

- each character record takes the carried spans over the fresh record (`carry_record`): levels are EXP, grown stats and HP / MP (`+0x000..+0x0F4`, `+0x104..+0x13C`), Seru magic `+0x13C..+0x185`, arts `+0x185..+0x196`, equipment `+0x196..+0x19E` and the extra accessory slots; the ability bits are rebuilt from the gear, the name and the rest stay the fresh record's;
- members the story has not introduced yet (Noa, Gala, Terra) are written into the roster without joining the party, so the story's join keeps the carried record (the join only seeds an empty slot);
- the bag carries without its quest and key items (the priced-zero items), so no story gate opens early;
- the per-character Seru capture log, learned arts and saved chains carry with their parts;
- an active pack's store carries too: its cards, its items and its worn gear, and its learned arts and spells (with the arts and Seru parts, through `World::expansion_carry_learned`).

Enemies scale on a curve over the cycle and the party's strongest level (`scaling::ng_plus_permille`): `1000 + 250 * cycle + 12 * (level - 1)` permille for an ordinary monster, `20` per level for a story boss, capped at `5x`, so a set piece stays a fight at a cleared game's levels. The curve multiplies the preset's enemy scale.

A pack can gate content on the run: while a pack is active the world raises the pack flags `run.ng_plus`, `run.hard` (`RunRules::is_hard`: Hard, Nightmare, or *Custom* with enemy stats at Hard's `x1.35` or more), `run.ironman` and `run.randomizer`, and the counter `run.ng_plus_cycle`, so a trigger or quest gates with `requires = { flags = ["run.ng_plus"] }`. Under retail rules nothing is raised.

## Ironman

An ironman run draws a run id at New Game, which its saves carry. The id mixes the random stream with the host's clock at the rules screen (`RunRulesState::run_entropy`), since every cold start's New Game begins on the same word of the stream.

The card writer every host shares (`write_save_into_card` and its siblings) keeps one save per run: after writing a save of an ironman run it erases every other save of that run from the card. When the party falls (the wipe that returns to the title) the world marks the run, and the host erases the run's save from port 1 (`ironman_erase_run`). Each scene entry owes an autosave, which the host writes over the run's own save or into the lowest free save number (`ironman_autosave`). Hardcore adds one rule: the battle Item command is refused, as a pack challenge's `no_items` rule refuses it - except in the sparring tutorial, whose Item lesson rewinds on any other pick and so would hold Tetsu's spar on it for good.

An erase marks the save's directory frame deleted (`0xA1`, `MountedCard::erase_save_block`), as the BIOS's own delete does.

## The randomizer

The in-engine randomizer reassigns game data from a seed string with no disc patch. The seed string is resolved to a number by the patcher's own rule (`legaia_randomizer::rng::seed_from_str`). Each part is applied at its reader, keyed by the run seed and the site, never by the order the player meets the sites and never through the game's `rand()` stream:

| Part | Reader | Rule |
|---|---|---|
| Encounters | the region and mean-rate roll sites, after a pack's substitution | the rolled formation's seats redrawn from the scene's own random-encounter monsters (`encounters::reroll_formation`), at most two species; the new formation is registered under `0xD000 | row`, below the pack formations |
| Monster stats | the battle-entry catalog swap (`run_rules_prepare_battle`) | each stat moved inside `0.8x..=1.25x` per monster (`bands::band_stats`) |
| Drops | the same swap | each dropping monster's item drawn from the sellable pool, its chance kept |
| Steals | both steal rolls (`Steal` and the spell steal) | the same, per monster |
| Shops | `try_arm_field_shop` | each slot drawn from the sellable pool per scene, shop and slot, no repeats within a shop |
| Chests and gifts | the field VM's give-item host | each item drawn from the sellable pool per scene and item |
| Starting bag | the New Game | five random consumables in place of the disc's starting items (`--starting-items 5`) |
| Casino prizes | the prize counters (`run_rules_prize_block`) | every counter's prizes shuffled together, each keeping its price and its unlock flag (`--casino shuffle`) |
| Special attacks | the battle-entry swap | the special-attack table's powers shuffled among its populated records (`--move-power shuffle`) |
| Elements | the battle-entry swap | the 8x8 affinity matrix's cells shuffled (`--element-affinity shuffle`) |
| Spell costs | the spell catalogue and the menu text's spell table, for the whole run | the MP costs of the named, costed spells shuffled among them (`--spell-cost shuffle`) |
| Gear stats | the equipment bonus table, for the whole run | each gear row's five stat bonuses traded within its slot (`--equip-bonus shuffle`) |
| Gear owners | the same table | each gear row's wearer mask traded within its slot (`--equip-mask shuffle`) |
| Weapon skill | the arm's AP cost at each scene's swing-cost read, and the Muscle Dome's | the three weapon families dealt among Vahn, Noa and Gala: a favoured weapon's arm costs `0x1E`, any other family's `0x2A` (`--weapon-specialty`) |
| Starting gear | the New Game | Vahn's weapon and body armour drawn from the gear he can wear; a piece a New Game+ kept stays on him |

The safety rules are the patcher's, read from the shared crate: the story bosses and the tutorial enemies (`monsters::PROTECTED_MONSTER_IDS`) keep their stats and never enter a random formation, the Gimard fight (`encounters::PROTECTED_FORMATION_IDS`) is never redrawn, scripted fights never pass the roll sites, a formation never exceeds `MAX_DISTINCT_SPECIES`, and a quest or key item (`items::ItemPools::keep`) never moves and never enters a pool - which is what keeps a randomized run completable. A pack's own fights keep the pack's monsters.

A chest's dialogue still names the item the script names; the bag receives the randomized one. Arts commands are not randomized in the engine: the arts input is read both from the battle's art-animation bank and from the menu's arts table, and a remap has to move both (the patcher's `--arts` writes the disc records both are read from). The parts are of these kinds:

- **Whole tables.** The starting bag, the casino, the special attacks, the elements, the spell costs, the gear and the weapon skill live in one table each, so the engine runs the patcher's own plan over it (`tables::plan_column`, `starting`, `equipment::redeal_rows`, `weapon_specialty`). The same seed string deals the same result on a patched disc and in the port (`run_rules_patcher_parity`, and one fight under shuffled elements, `element_rule_page`). These start off when the randomizer is turned on, and a run saved before they existed plays on without them.
- **Run-wide tables.** The spell costs and the gear are read in the field as well as in battle, so their redeal is in for the whole run rather than for a fight (`world::run_rules_tables`): a New Game or a save's load puts it in over the disc's tables and takes the last run's out, and a host's install of the disc's tables (each scene entry re-installs the catalogues) keeps it. The pause menu's and the shops' equip restrictions follow the redealt rows on the menu's next tick (`MenuRuntime::sync_equip_info`).
- **Per site.** The other parts meet their sites one at a time, where the patcher's plans need the whole disc at once. Each is the patcher's `random` mode with order-independent site keys (`sites::site_rng`), so a seed names a different deal there.

## Boss Rush

Boss Rush fights the story bosses back to back from a New Game. Each stage is a scripted battle row of a retail scene (`boss_rush::RETAIL_STAGES`): Gimard, Caruban, Songi, Zeto, Xain, Dohati, Koru and Cort. The run seeds Vahn, Noa and Gala in their starter gear, each fight with the [Ra-Seru stages](../formats/equipment-table.md#the-scene-pickers-party) the story has brought to its scene; before each stage the host enters the stage's scene as an opening leg, the party is raised to the stage's level through the ordinary EXP path and rested, and the fight is armed the way `play-window --battle` arms a row (its record's flag arm and music replayed, then the encounter transition).

An active pack's bosses follow the retail stages, easiest first: each at the level its quest chain first admits it at plus two (`legaia_engine_expansion::quest::boss_chain_levels`: the highest `min_level` along the prerequisite chain and the `reach_level` objectives that chain completes), and a boss no quest names at the last retail stage's level plus five per such boss.

A won stage pays `STAGE_PURSE` gold and opens the intermission: next battle, rest, buy supplies (resolved by name against the disc's item table), or give up. A lost stage ends the run. The clock counts the frames a stage is entered and fought, not the intermission. The leaderboard (`BossRushRecord`: runs, clears, the most stages, the fastest clear) lives on the world and rides every save the session makes.

## The rules screen

The title's NEW GAME opens the rules screen (`engine-session` `open_run_rules_screen`) on both hosts, except in retail-faithful mode, where NEW GAME is retail's straight start. It opens on the host's [starting values](#one-value-for-each-setting), which are the retail rules unless the player has set them, on the *Run* tab with the cursor on *Begin*, so one confirm is the original New Game.

### Presses around the opening

A player pressing Start or Cross repeatedly through the title must not begin a run on rules they have not seen. Both hosts pass the pad word through `engine-session` `screen_gate::ScreenGate`, which is closed as each front-end screen comes up:

| Rule | Closed for | What it takes meanwhile |
|---|---|---|
| `Decision` | the rules screen | directions, L1 and R1 after 6 ticks; a confirm only once 24 ticks (0.4 s) pass without a press of any kind, 45 (0.75 s) after two dropped ones |
| `Loaded` | the first screen after a start's loading | nothing for 60 ticks |
| `Seen` | the title, Continue, Options | nothing for 6 ticks |
| `Scene` | a scene entered from the title | directions only, for 6 ticks |

The gate counts the ticks the host runs, not wall time. A frame runs at most four, so the presses the window system queued behind a frame that blocked for seconds still arrive at a closed gate. A button held across the change stays out until it is let go. On the page a tap or a click on the rules screen, *Begin* and *Back* included, is a press like any other. Scripted runs leave the gate open.

The rules screen draws in 2D, so on a first start it waits only for the 2D pipelines (`loading_tier`); the scene's go on building behind it, and what is left of them shows on the loading window after *Begin*. While the gate keeps confirms out, the key hint stays off the screen; someone who keeps pressing reads there that the buttons have to be let go (`RulesSetupSeat::hint_held`).

Its rows sit on tabs (`setup::SetupTab`), switched with L1 / R1:

| Tab | Rows |
|---|---|
| Run | the mode (Story or Boss Rush), ironman (Off, On, Hardcore), *Begin*; under Boss Rush, its record and stages |
| Difficulty | the preset, with every scale it sets listed under it (`Knobs::rows`), or under *Custom* each knob as a row |
| Party | the [party rules](#party-rules) |
| Start | the [start rules](#the-start-of-the-run) |
| NG+ | the save to carry from, then the seven keep switches while one is picked |
| Random | on or off, then the seed and the parts (`Randomizer::parts`) while it is on |

Up / Down pick a row, Left / Right change it, repeating while held on a value with a range (`RulesSetup::step_held`; the selected row shows the menu's gold arrows the same step either side of its value), Cross confirms, Square puts the tab on screen back to the original game's rules (`RulesSetup::reset_tab`), Start begins the run, Circle returns to the title. A list longer than the window scrolls, marked with the menu font's own list arrows (icons `0x67` / `0x68`).

A help window says what the selected row does at its current value (`RulesSetup::help`), a summary line under it gives the run as the pause menu will (`Hard / NG+1 / Ironman / Seed RIM-0042`), and the key hint names the host's own bindings or the last pressed controller's buttons (`engine-screens` `run_rules::PromptKeys`, built from each host's `prompt_label`, the minigame captions' rule).

Start on the original game's rules begins at once, so one confirm is still the retail New Game; any other rules open a confirm window first (*Begin with these rules?*, listing each rule that differs, `RulesSetup::confirm_lines`), sized to its content and centred over the rows as the game's choice windows are (`run_rules_screen::list_window_frame`), past five rules in two columns. Cross on the New Game+ row opens the save list (`setup::SetupOverlay::Sources`): every readable save on either card port with its leader, the place it was written and its play time (the launcher's and the Continue screen's summary), and the help names its card and the cycle it would start.

A Boss Rush hides the rows it ignores: the keep switches (it seats its own party, so only the cycle's stronger monsters carry) and the randomizer parts it never reads (`RulesSetup::BOSS_RUSH_PARTS`: drops, steals, special attacks, elements, spell costs, gear and weapon skill stay; its fights are scripted, it buys by name, opens no chest, fights the protected story bosses and re-seeds the party's gear). The run tab then lists its record (the best any save on the cards or the session holds) and its stages with their levels, the active pack's bosses after the retail eight, the stages on one three-column grid (each name left, its level right-aligned in its cell).

Left / Right on the seed row rolls a readable seed; Cross opens the seed editor (`setup::SeedEditor`), a letter grid over the rows: the capitals, the dash and the digits, then *Del* and *Done*. Cross types the cell, Circle erases (and leaves an empty grid), Start takes the seed.

A keyboard types into the same editor: the native window sends letters, digits and the dash to it while it is up (Backspace erases, Enter takes the seed, Escape drops the edit), and the page lays a text box over the editor's text line (`play_run_rules_seed_rect`), whose text the engine filters to the characters the font draws. An empty seed keeps the old one. Only the [whole-table parts](#the-randomizer) deal the same as the disc patcher from one seed; the screen does not say so.

On the page a tap or click goes to the engine, which resolves it from the geometry it draws (`run_rules_screen::rules_menu_hit`, `engine-screens` `run_rules::setup_tap`, `play_run_rules_tap`): a tab, a row (the first tap selects it, a second acts as Cross), the left or right half of a value (a step back or forward), a window's choice, a seed cell; *Begin* and *Back* buttons sit under the canvas (`play_run_rules_button`).

The screen is drawn in the game's own menu style (`engine-ui` `run_rules_screen::RulesMenuView`): the pause menu's 9-slice windows over black, the carved title-tab plaques for the tabs (those off screen darkened), the pointing hand as the cursor, the menu inks. Its sprites sample the system-UI chrome atlas both hosts already hold for the pause menu, its labels the menu font; the black backdrop is a screen prim. Every piece is laid out on the 320x240 stage through the one stage transform (`pause_menu::stage_transform`), which is also the native window's scene viewport for screen prims, so the windows, the backdrop and the text stay together at any window size.

The screen sits on the world (`RunRulesState::setup`), so the shared screen layers draw it (`engine-screens` `run_rules::active_screen`): the native window through its screen-prim pass, its system-UI sprite pass and its text layer, the browser play page on the title's menu canvas (`play_run_rules_draws_json`). The Boss Rush intermission and result are the same composition with the screen's title on one plaque (`run_rules::boss_rush_screen`), drawn in the field through the same passes. The pause menu shows the run's summary line at the foot of the root panel; under retail rules it shows nothing.

## Saves and replays

The run's block is versioned JSON (`save::RunSave`): the rules, a Boss Rush in progress, the leaderboard, the ironman run id and the [extra accessories'](#accessory-slots) wearers. An LGSF file carries it in the optional `LGXF` block after `LGXD`; a card block carries it as the engine-ext tail's fourth `u16`-length segment, after the expansion one, reserved first so the ironman id outranks a quest log. A run with retail rules, no Boss Rush and an empty leaderboard writes no block, unless a [settled mark](#saves-from-before-the-settings-were-joined) has to be kept.

A j-replay-v1 file records the rules as a value row, `set = "run_rules"` with the rules as a `rules` table, noted whenever the world's rules change ([`determinism-replay.md`](../tooling/determinism-replay.md)). The row sets the rules; a New Game+ carry needs its source save, which a replay does not hold.

## Patcher options in the port

Where each [disc patcher](../tooling/randomizer.md) option stands in the port. A *session tweak* is a switch of the host rather than of the run ([`gameplay-tweaks.md`](gameplay-tweaks.md)); a rule of the same name on the rules screen rides the run's saves. A disc patched with any option still plays patched in the port where the option is data.

| Patcher option | In the port |
|---|---|
| `--encounters`, `--drops`, `--steals`, `--shops`, `--chests`, `--monster-stats` | run rule: the randomizer's parts |
| `--enemy-stat-scale` (uniform), `--exp-scale`, `--gold-scale`, `--enemy-attack-count` | run rule: the difficulty's knobs; the options rows of the same names |
| `--seru-catch-rate` | run rule: *Seru catch rate*; the options row of the same name |
| `--spirit-ap`, `--damage-ap` | run rules: *Spirit AP*, *AP from damage*; the options rows of the same names |
| `--shiny-seru`, `--flee-exp`, `--equipment-drops` | session tweaks |
| `--jewel-fix`, `--fortress-encounter-fix` | session tweaks |
| `--approach-softlock-fix`, `--conkram-freeze-fix` | not applicable: the port cannot reach the defect |
| `--starting-level`, the bag toggles, `--all-warps` | run rules: the *Start* tab |
| `--starting-items`, `--casino`, `--move-power`, `--element-affinity`, `--spell-cost`, `--equip-bonus`, `--equip-mask`, `--weapon-specialty` | run rules: randomizer parts, the same deal from the same seed in shuffle mode |
| `--start-with` | missing: a list of any items has no row on a pad |
| `--arts`, `--arts-power` (per art; *Arts power* scales them all), `--super-art-power`, `--arts-ap-cost`, `--arts-ap-grant` | missing, hard: the command string, its menu row and the animation bank move together |
| `--doors`, `--door-coupling`, house doors | missing, hard: the safety check walks every scene's script on the disc |
| `--encounter-scope`, the solo-strong pass | missing, hard: a foreign monster needs its battle assets and the whole disc's averages |
| `--enemy-hp-bar`, `--enemy-ally`, `--seru-trade`, `--show-super-arts`, `--oscillating-ap` | missing, hard: each is a battle or menu mechanic of its own |
| `--unused-enemies`, `--unused-items`, `--custom-items`, `--super-arts-pack`, `--delilas-*` | not applicable: disc content; an expansion pack is the port's form |
| `--swing-cost`, `--equip-owner`, `--fishing-price`, `--earth-egg-price`, `--rename-location`, textures, language | not applicable: hand edits of one record on a disc |

## Tests

| Test | Crate |
|---|---|
| `retail_rules_are_the_identity`, `presets_order_and_step`, `rules_round_trip_and_summarise` (`rules`); `the_curve_grows_with_cycle_and_level_and_favours_bosses` (`scaling`); `a_run_walks_its_stages_and_records`, `the_intermission_cursor_wraps` (`boss_rush`); `retail_writes_nothing_and_rules_round_trip` (`save`); `knob_rows_read_as_multipliers`, `an_older_rules_block_decodes_with_every_part_on`, `custom_knobs_step_inside_their_bounds_and_save`, `party_rules_scale_catches_and_growth`, `start_rules_step_and_write_only_what_differs` (`rules`) | `engine-run-rules` |
| `one_confirm_starts_the_retail_game`, `start_begins_the_run_from_any_row_and_tab`, `tabs_wrap_and_keep_their_cursors`, `rows_set_every_rule`, `the_seed_is_typed_on_the_grid_or_the_keyboard` (`setup`); `custom_difficulty_edits_its_knobs_and_remembers_them`, `the_save_list_picks_a_source_and_starts_its_next_cycle`, `a_boss_rush_hides_the_rows_it_ignores`, `taps_act_as_the_pad_does` (`setup`) | `engine-run-rules` |
| `retail_rules_leave_every_reader_alone`, `difficulty_presets_apply_and_clear`, `staged_rules_take_over_at_new_game_and_round_trip_the_save_block`, `ironman_marks_the_run_on_a_wipe_and_owes_autosaves`, `ng_plus_carries_the_chosen_parts`, `the_randomizer_is_a_function_of_its_seed`, `a_custom_run_at_hards_enemy_stats_raises_run_hard` (`world::tests::run_rules`); `carry_copies_only_the_chosen_spans` (`world::run_rules`); `the_runs_catch_rule_reads_over_the_monsters_chance`, `the_growth_scale_levels_magic_faster_or_slower` (`world::tests::seru_absorb`); `the_runs_ap_amounts_are_the_ones_read`, `the_start_rules_seed_the_bag_and_the_warps` (`world::tests::run_rules`) | `engine-core` |
| `a_change_makes_a_preset_custom_and_changing_it_back_names_it_again`, `retail_values_are_the_retail_rules`, `a_fold_is_the_product_inside_the_ranges` (`values`) | `engine-run-rules` |
| `a_run_has_one_value_for_each_setting`, `a_change_in_a_preset_run_makes_it_custom`, `an_old_save_takes_the_multiplied_options_in_once`, `a_run_put_back_to_retail_is_not_folded_again`, `retail_mode_neither_folds_nor_marks_an_old_save` (`world::tests::run_rules`) | `engine-core` |
| `an_older_files_shared_settings_are_carried_for_its_saves`, `the_carried_set_reaches_the_world` (`session_switches`); `the_rules_screen_opens_on_the_options_values` (`run_rules`) | `engine-session` |
| `the_page_never_writes_a_runs_values_back` (`play_toggles`) | `web-play` |
| `picks_are_stable_per_key_and_spread_across_keys`, `kept_items_and_the_empty_sentinel_never_move`, `bands_hold_and_protected_monsters_keep_their_stats`, `rerolls_keep_the_seat_count_the_species_cap_and_the_guard`, `priced_items_pool_and_named_free_ones_are_kept` | `randomizer` |
| `the_menu_keeps_each_label_in_its_window`, `the_tabs_fill_the_window_without_touching`, `hidden_rows_are_marked_with_the_list_arrows`, `taps_land_where_the_screen_draws`, `the_seed_grid_covers_the_rows_under_it`, `one_heading_is_a_title_plaque`, `the_value_arrows_sit_the_same_step_either_side_of_the_value`, `fact_lines_share_one_grid`, `the_confirm_is_sized_to_its_content_and_centred` (`run_rules_screen`); `each_goods_count_fills_the_window_without_overlap` (`menu::screens::equipment`), `the_status_pages_hold_every_goods_count` (`status_screen`) | `engine-ui` |
| `the_setup_screen_lists_the_rows_and_the_run`, `the_difficulty_tab_lists_its_scales_and_the_packs_rates`, `a_boss_rush_fills_the_run_tab_with_its_stages_and_record`, `the_confirm_and_the_save_list_are_windows_over_the_rows`, `the_hint_names_the_hosts_keys` (`run_rules`) | `engine-screens` |
| `the_battle_tables_and_the_casino_match_a_patched_disc`, `the_start_rules_match_a_patched_disc`, `the_spell_costs_match_a_patched_disc`, `the_gear_bonuses_and_owners_match_a_patched_disc`, `the_weapon_specialty_matches_a_patched_disc` (disc-gated, `tests/run_rules_patcher_parity.rs`) | `parity` |
| `the_elements_part_moves_a_casts_damage_with_its_cell` (disc-gated: five Seru casts with the part off, on, and on a disc the patcher shuffled with the same seed, which deals the same damage) | `web-play` |
| `the_rules_screen_draws_nothing_until_opened` (`play_run_rules`) | `web-play` |
| `erasing_a_save_frees_its_block` (`emu`) | `save` |
| `ironman_keeps_one_save_and_a_wipe_erases_it` (`card_write`); `every_count_equips_saves_and_gives_back`, `a_card_block_carries_every_count`, `an_extra_accessory_follows_its_copy_in_the_bag`, `new_game_plus_between_counts_loses_nothing`, `scripts_reach_the_slots_the_run_has`, `a_full_stack_keeps_a_closed_slots_item` (`tests/accessory_slots.rs`) | `engine-menu-runtime` |
| `the_shoulders_switch_the_rules_tabs`, `the_best_boss_rush_record_wins` (`run_rules`) | `engine-session` |
| `boss_rush_rows_seat_their_bosses`, `boss_rush_runs_its_first_stages` (disc-gated, `tests/boss_rush_disc.rs`); `switches_round_trip_in_every_shape` (`replay`); `seed_keys_type_capitals_and_digits` (`window::event_handler::keyboard`) | `engine-shell` |

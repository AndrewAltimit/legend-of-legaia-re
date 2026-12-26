# Expansion packs: battles and progression

Two files of an expansion pack shape its fights: `battle.toml` (monsters, formations, encounter overrides, bosses) and `progression.toml` (the XP curve, EXP and gold multipliers, enemy level scaling, level-up rewards). Both are optional and every field in them is optional, so a pack writes only what it changes. The parser is `legaia_expansion_format::{battle, progression}`; the runtime kernels are `legaia_engine_expansion::{battle, progression}`; the `World` hooks are `crates/engine-core/src/world/expansion.rs`.

With no pack active every hook is the identity, and the retail game plays bit for bit (`engine-core` test `expansion_battle::no_pack_and_a_dropped_pack_play_the_retail_fight`).

## Ids

Every key in these files is local to the pack. The engine qualifies it with the pack id: key `ash_court` in pack `sample` is `sample:ash_court`. A reference may use either form; a reference into another pack is refused.

Disc content is named only by coordinate ([`DiscRef`](../../crates/expansion-format/src/refs.rs)): a retail monster by its 1-based monster-archive id (`{ kind = "monster", id = 73 }`), an item by its item id (`{ kind = "item", id = 12 }`), a music cue by its sound-test index (`{ kind = "bgm", id = 30 }`).

## Monsters

```toml
[monsters.ashen_caruban]
base = { kind = "monster", id = 73 }
name = "Ashen Caruban"
hp = 30000                 # a bare number sets the stat
attack = { mul = 1.8 }     # { mul = x } scales the base monster's
exp = { mul = 12.0 }
drop = { item = { kind = "item", id = 12 }, chance_pct = 50 }
steal = { item = { kind = "item", id = 9 }, chance_pct = 25 }
element = 3
spells = [0x81]
```

A pack monster is always **derived** from a retail one. It keeps the base monster's mesh, animations, attack set, sounds and Seru, which the engine reads off the player's disc; the pack changes its numbers.

| Field | Effect |
|---|---|
| `base` | The retail monster it is built on (required). |
| `name` | The battle HUD name. |
| `hp`, `mp`, `exp`, `gold` | Set or scaled; limited to `0..=65535`. |
| `attack`, `defence`, `agility`, `speed`, `intelligence` | The record stats ATK, UDF + LDF, AGL, SPD, INT. |
| `drop`, `steal` | The victory drop and the Evil God Icon steal, item and percent. The item is a retail id or a pack item ([items](expansion-pack-items.md#battle-aliases)). |
| `element` | Element id `0..=7` (`7` neutral). |
| `spells` | Spell ids the monster AI may cast, at most three; replaces the base's. `[]` takes them away. |
| `script` | The monster's own battle AI in place of the base's retail picks ([boss scripts](#boss-scripts)). |

The battle stats are **record** values, not what the fight installs. The battle loader boosts the record by the fight's class exactly as it does a retail one: a scripted fight installs ATK `x5/4`, both defences `x2` and INT `x9/8`, a random encounter defences `x7/4` and INT `x5/4` (`MonsterDef::installed_stats`, [`battle.md`](../subsystems/battle.md)). Record stats clamp to `0x3FFF` so the scripted doubling cannot wrap 16 bits.

A monster without a script swings until its action gauge is spent: `agility` (which no fight class boosts) divided by what its base's swings cost, `16` to `60` each for most monsters. Bases met late in the game carry gauges of `120` and up, which is three to seven swings a turn. That is several times what the same attack does on a base with a small gauge, so set `agility` along with `attack`. About `1.8` times the average cost gives one or two swings.

Many bases also bring a spell of their own, sometimes a heal. Heal (`0x2E`) and Hyper Heal (`0x2F`) restore 200 and 800 HP, but the retail rule compares signed 16-bit numbers: on a monster with more than 32,767 HP missing they restore the whole bar. Give the companions of such a boss `spells = []` or a list of their own.

A scripted `attack` needs a clip that hits. A few retail bosses only cast, and the hit frame of their one attack clip lies past its end, so that attack never lands: base 168 is one. Give such a base spells only.

<a id="pack-monsters-fight-under-their-base-monsters-id"></a>

### Monster id in battle

The monster id in a battle seat selects everything read from the disc for that seat - mesh, action clips, the AI's swing entries, the battle heap layout - in both play hosts. A pack monster therefore keeps its base monster's id. During a fight the engine puts the pack monster's numbers into the catalog under that id and restores the scene's entry when the fight ends (`World::expansion_prepare_battle` / `expansion_end_battle`).

The consequence for authors: one formation holds one version of each base monster. A formation of two `ashen_caruban` is fine; `ashen_caruban` beside a retail Caruban, or with a second Caruban variant, is a validation error.

## Formations

```toml
[formations.ash_court]
label = "Ash Court"
monsters = ["ashen_caruban", { kind = "monster", id = 12 }]
scripted = false
```

A slot is a pack monster key or a retail monster ref. A formation may continue in [waves](#waves). `scripted = true` makes the formation a retail-style boss fight: no escape, the boss battle intro, the alternate seat layout and the scripted stat boost (the formation header byte `record[+0]`, [`encounter.md`](encounter.md)).

Pack formations are registered in the formation table at ids `0xE000` and up, in key order, after the scene's own MAN rows. They are registered again before every pack fight, because loading a scene's MAN refills the table.

### Formation size

A formation holds at most four monsters at once. The battle actor table has eight seats: the party takes seats `0..=2`, and seat `7` is the summon seat, where every Seru cast puts its creature, which leaves four monster seats, `3..=6`, beside a full party (the monster block starts on the seat after the last party member: monster seat `k` is actor seat `party_count + k`). Retail's largest formations are four monsters, so four is both the retail and the engine limit; a fifth monster would share the summon seat with the first summon cast. A fight with more enemies than that brings them in [waves](#waves): later monsters take the seats of those that have fallen.

## Waves

```toml
[formations.tower_gauntlet]
label = "Tower Gauntlet"
monsters = ["ironhide_ogre", "ironhide_ogre"]        # wave 1

[[formations.tower_gauntlet.waves]]                  # wave 2
monsters = ["ember_lizard", "ember_lizard", "ember_lizard"]

[[formations.tower_gauntlet.waves]]                  # wave 3
monsters = ["runed_golem", "ironhide_ogre"]
arrival = "refill"
count = 6
max_standing = 3
```

`monsters` is the first wave, the monsters the battle starts with. Each `[[formations.<key>.waves]]` table after it is one more wave, in order. The battle does not return to the field between waves. A wave's monsters take the monster seats of the fight in progress, and a "Wave N / M" banner is shown for about two seconds (the duration of the battle's timed message) as a wave begins. When the last wave is defeated, the ordinary victory runs once.

| Field | Effect |
|---|---|
| `monsters` | The wave's monsters, pack keys or retail refs. |
| `arrival` | `wipe` (the default): the whole wave, at most four monsters, enters at once when every monster is down. `refill`: one monster per freed seat, at the start of a round. |
| `count` | `refill` only: arrivals in all, cycling through `monsters` (default one per listed monster, at most 64). |
| `max_standing` | `refill` only: no arrival while this many monsters are standing (default four). |

A formation lists at most 16 waves after its first.

<a id="when-a-wave-arrives"></a>

### Wave arrival

A `wipe` wave arrives at the moment the action that downed the last standing monster resolves: the battle action SM's end-of-action wipe scan asks the `World` for more monsters before it signals the victory, and seats them before any frame sees an empty monster side. The round then continues: party members who have not had their turn act against the new arrivals, and the next round starts with a new initiative roll for every seat.

A `refill` wave fills free seats at the start of each round, before the round's initiative roll, so its arrivals act in that round. If all monsters are down, it also fills every free seat at once. If a wave needs more seats than the current layout has, the layout changes to a wider one, and the monsters still standing move to its seats. The next wave, of either kind, takes over once a `refill` wave has sent its `count`.

### Spoils

Every monster of a wave is added to the fight's formation, so the victory pays for all of them together: the EXP of every wave summed (then the pack's `xp_mul`, the retail `3/4` share), the gold accumulated over every monster (then the retail halving and the pack's `gold_mul`), and one drop roll over every seat. A fight the party flees or loses pays nothing, as any fight.

### One version of each base monster

A pack monster fights under its base monster's id, and one catalog swap covers the whole battle, so the one-variant rule holds across all of a formation's waves together: an `ashen_caruban` in wave 1 and a retail Caruban in wave 3 is a validation error.

### Escape and bosses

Escape is possible between and during waves unless the formation is scripted (`scripted = true`, or a `no_escape` boss's formation). A boss whose formation has waves pays its `reward_items` and `reward_gold` once, after the last wave.

## Encounter overrides

```toml
[[encounters]]
scene = "chitei2"
retail_weight = 3
formations = [{ formation = "ogre_pack", weight = 2 }, { formation = "forge_guard" }]
steps = [120, 240]
```

An override changes what one scene (by CDNAME name) rolls.

- Without `steps`, retail's own rate decides *when* a fight comes (the region roll, or the mean rate where there is none, with every Incense and accessory modifier), and the override decides *which*: one `rand()` picks among the listed formations by weight, with the retail roll's own formation keeping `retail_weight` (default `0`, which replaces every retail fight in the scene).
- With `steps = [min, max]`, the pack sets the rate: a counter with a random start in `min..=max` counts field steps, and a fight starts when it runs out, so a scene without fights in retail can have encounters. The session's transition and post-battle grace, the Incense window and the engaged hold still gate it.

## Bosses

```toml
[bosses.ash_king]
formation = "ash_court"
no_escape = true                     # the default
music = { kind = "bgm", id = 30 }
reward_items = [{ item = { kind = "item", id = 233 }, count = 1 }]
reward_gold = 50000
once = true
intro = "ash_king_intro"            # cutscenes.toml: played as the fight is called
outro = "ash_king_fallen"           # cutscenes.toml: played on the field after a win
loss = { map = "ash_camp", spawn = "fire", line = "ash_camp_wake" }
```

A boss is a formation plus staging. `no_escape` marks its formation scripted. `music` replaces the battle track for this fight (when the host's battle-music swap is on): a retail cue or a pack track, with `audio.toml`'s `music.boss` used when it is unset ([audio](expansion-pack-audio.md#boss-music-phases-and-warnings)). `reward_items` and `reward_gold` pay on victory on top of the formation's spoils, and appear in the spoils' drops and gold; a reward item may be a pack item, which goes to the pack bag with a message on screen ([items](expansion-pack-items.md)). A `once` boss refuses a second start after a victory (`World::expansion_boss_cleared`).

`intro` and `outro` play on the field before and after the fight. An intro is a [cutscene](expansion-pack-cutscenes.md) played when anything starts the fight (a dialogue choice, a quest start, a trigger, a cutscene's `boss` step), and the fight starts when it ends or is skipped (`World::start_expansion_boss` starts the cutscene and keeps the boss, the cutscene's end queues the fight). An intro that belongs to another map or cannot start is skipped, and the fight starts at once. An outro is queued as the won fight pays out and plays back on the field once the results and the quest's own lines are done. Neither may hold a `battle`, `boss` or `warp` step. A banner, music or sound during the fight is set in the [boss script's](#phases).

`loss` says where a lost fight leaves the party. Without it a loss is a game
over. With it the fight returns to the field through retail's scripted-loss
latch, the party is restored to full HP and MP, moved to `spawn` of the pack map
`map`, and the `dialog.toml` line `line` plays there
(`World::start_expansion_boss`, `BossLoss`). An ironman run still ends.

### Battle stage

```toml
[bosses.ash_king]
formation = "ash_court"
stage = { scene = "jou", index = 1, tint = [150, 110, 170] }

[formations.ash_court]
monsters = ["ashen_caruban"]
stage = { scene = "rikuroa" }              # the block's own pick
```

A fight is fought on the retail stage of the room it starts in: the stage stream set by the room's region ([stage stream selection](../subsystems/battle-stage-camera/background-backdrop.md#stage-stream-selection)). `stage` selects another by coordinate, on a boss or a formation; a boss's setting takes precedence over its formation's.
`scene` is a CDNAME block and `index` the block's `index`-th battle-stage stream (`scene_tmd_stream`) in bundle-slot order, `0` the first; if left out, the stream that a fight in that block uses when no region sets one (`ProtIndex::battle_stage_entry_for_scene`). The stream contains the whole stage: the backdrop model (the shell), drawn twice; the transform of its second copy and its outdoor class, from the stage tables; and the ground-grid tile, whose page and palette are in every stage stream at the grid's fixed address.

`keep_object_1` keeps the backdrop model's object 1, which battle init removes unless the room's region keeps it (nilboa's horizon ribbon is one such object). `tint` multiplies the stage's own palettes per channel, `128` unchanged and `255` about double (`psx_tim::tint::tint_bgr555`): the textured shell and the ground tile take it; the shell's untextured `F*` / `G*` panels keep their colours. The stage's palettes are tinted when the stage stream uploads them again at the start of the battle (`resolve_battle_stage`), so both hosts draw the same stage from one VRAM.

The validator checks the block against the disc and, with a disc resolver, the index against the block's stage streams (`DiscResolver::battle_stage_count`). At run time if a coordinate matches no stage stream, the room's own stage is used. With no pack, the choice is retail's.

Quests and maps start fights through two `World` entry points: `start_expansion_battle(formation)` and `start_expansion_boss(boss)`. Both go through the ordinary encounter path - transition, battle music, `begin_encounter_battle` - as `World::force_encounter` does.

## Boss scripts

```toml
[monsters.cinder_warden.script]
target = "random"
immune = ["sleep", "confuse", "stone"]
last_stand = { line = "warden_last" }
enrage = { when = { round = 15 }, line = "warden_inferno", attack = { mul = 1.25 } }

[[monsters.cinder_warden.script.phases]]      # phase 1 opens the fight
moves = [
    { attack = 0, weight = 3 },               # the base monster's first swing
    { spell = 0x25, weight = 1, cooldown = 2 },
]

[[monsters.cinder_warden.script.phases]]
when = { hp_below_pct = 50 }
line = "warden_rage"
attack = { mul = 1.3 }
summon = ["pyre_wisp"]
moves = [
    { attack = 2, hits = 2, weight = 3, target = "lowest_hp" },
    { spell = 0x46, weight = 2, charge = true, charge_line = "warden_charge" },
]
```

A pack monster with a `script` table fights with the script's AI in place of its base monster's retail AI: on each of its turns the script, not the retail picker, chooses the action and the target. A pack monster without one keeps the base's AI, and a fight with no scripted monster does not use the script runtime.

The parser is `legaia_expansion_format::boss_script`; the kernel `legaia_engine_expansion::boss_script`; the `World` hooks `crates/engine-core/src/world/expansion_boss.rs`.

<a id="moves-are-disc-content"></a>

### Moves

A move names retail content by index and never carries a number of its own:

- `attack = n` is the `n`th (0-based) swing of the base monster's attack list: its archive swing records, the entries the retail picker rolls over (tags `0x0C..=0x1F` with an AGL cost, listed by `asset monster-archive --id N` and by the workbench's swing picker). The move uses that entry in the ordinary attack states, so the clip, the hit events and the swing's power byte are the disc's. `hits` repeats the swing up to eight times in one turn.
- `spell = id` is a spell-table id, cast through the retail cast path like the `spells` list of a pack monster: MP cost, cast states, the move-power record and impact status. A capture-class special (a streamed cast module) is looked up in the disc table, as for the retail monster AI's own scripted casts. If the monster does not have enough MP for a cast, it makes a physical strike, as in retail.

A swing index past the base's list, or a spell id that is not on the disc, makes the monster use the retail AI's choice for that turn; the disc-gated test `expansion_boss_script_disc` checks every sample-pack move against the disc.

### Phases

`phases` is an ordered list. The first is active from the start of the fight and has no `when`. Each later one begins when any condition in its `when` is true:

| `when` | Holds when |
|---|---|
| `hp_below_pct` | The monster's HP is below this percent of its maximum. |
| `round` | The battle has reached this round (the first is `1`). |
| `allies_down` | At least this many monsters of the fight have fallen. |

Phases run forward only: a monster healed back above a threshold stays in its phase. The checks run at the start of each round and at the start of each of the monster's turns, and one check may begin several phases in order. A phase applies its changes once, as it begins:

| Field | Effect |
|---|---|
| `line` | A pack dialog line shown as the battle banner. |
| `moves` | The weighted move list; a phase that lists none keeps the moves before it. |
| `target` | The phase's targeting rule. |
| `attack`, `defence`, `agility`, `speed`, `intelligence` | Set or scale (`{ mul = x }`) the monster's current battle stat and its base value. |
| `element` | The monster's element (`0..=7`); the affinity matrix reads it as attacker and defender, so it changes what the monster resists. |
| `heal_pct` | Restores this percent of maximum HP. |
| `summon` | Monsters that enter free monster seats at the next turn boundary. |
| `music`, `sound` | Music that cross-fades in as the phase begins, and a sound played then ([audio](expansion-pack-audio.md#boss-music-phases-and-warnings)). |
| `flash` | `{ color, frames }`: a full-screen flash of `color` fading out over `frames` (default `30`). |
| `tint` | `{ color, frames, mode }`: a colour laid over the battle from this phase on, faded in over `frames` (default `40`), added (`mode = "add"`, a glow) or subtracted (`"subtract"`, a shade); `[0, 0, 0]` clears an earlier phase's. |

The flash and the tint are a screen layer of the battle (`BattleRuntime::phase_screen`, the same type as the cutscene screen layer), drawn by both hosts together with a cutscene's layer, under the battle HUD text (`World::expansion_cutscene_screen`); the fight's end clears them. A flash is `1..=600` frames and not black, a tint ramp at most `600` frames (validator errors).

### Choice of move, target and announcement

Each turn draws once from the battle RNG over the `weight`s of the current moves (no draw when only one move is ready), so a fight replays bit for bit. `cooldown` keeps a move out of the draw for that many of the monster's own turns; if every move is on cooldown, the one with the shortest wait is used.

`target` picks among the living party: `random` (one draw), `lowest_hp`, `highest_attack`, and `healer` (a member who knows an ally-side spell, the most MP first; with none, the most MP). A move's own rule comes first, then the phase's, then the script's (`random` by default). A spell that does not target one enemy (but the whole party, or an ally) keeps its own targets.

A move with `charge = true` is announced (telegraphed): on the turn it is picked the monster only gathers power, `charge_line` (or a generic "gathering power" line) is shown as the banner, and `charge_sound` plays; on its next turn the move lands with no draw.

A spell move casts through the retail cast path, which replaces a cast with a swing if the monster has too little MP. With `ignore_mp = true` the monster casts it at any MP and uses none (when the move is picked, the spell's cost is added to the monster's MP, and the cast then subtracts it again), so an important scripted spell is always cast; the validator refuses it on a swing.

### Enrage, immunities, last stand

- `enrage` is a phase that depends only on `when.round` and applies once, on top of the current phase; its `moves`, when set, replace the phases' for the rest of the fight. With no `line` its banner reads "<name> is enraged!".
- `immune` lists statuses that have no effect on the monster (`venom`, `toxic`, `numb`, `sleep`, `confuse`, `rot`, `curse`, `stone`): every battle frame removes them (tracker entry and status-word bits) before anything reads them.
- `last_stand` leaves the monster at 1 HP after the first lethal blow of the fight, with its `line` (or "<name> refuses to fall!") as the banner. The next lethal blow kills.

### Banners

Every line is shown on the battle's timed-message line, which the wave banner also uses, for about two seconds. If another banner is on screen, the new one waits in a queue, so a phase change and an announced move on one turn are shown one after the other. A banner is one row: the line's first page, rows joined, and the validator warns past 40 characters.

The three stock banners - an enrage with no `line`, a charge with no `charge_line`, a last stand with no `line` - read the pack's own `dialog.toml` lines when it has them, so a pack written in another language words them its way; without them the engine's English wording stands. In each, `<name>` is replaced by the boss's name.

| Dialog line | Engine wording |
|---|---|
| `boss_enraged` | `<name> is enraged!` |
| `boss_charging` | `<name> is gathering power!` |
| `boss_last_stand` | `<name> refuses to fall!` |

```toml
[lines.boss_last_stand]
text = "<name> ne tombe pas !"
```

### Summons

A summoned monster enters a free monster seat (one whose monster has fallen, or one not yet used) in the same way as a wave, at the next safe point: if the phase changes at the start of a round, it enters before the initiative roll and acts in that round; if the phase changes on the boss's own turn during a round, it enters when that turn ends, before the next actor is picked (the point at which a `wipe` wave arrives), and first acts in the next round. In both cases both hosts load its mesh, and it counts for the fight's spoils. If the summons need more seats than the layout has, the layout changes to a wider one and the standing monsters move to its seats. With no free seat (four standing), the summon is skipped.

Summons fight in the same battle, so they count toward the [one-version rule](#one-version-of-each-base-monster) with the formation's waves.

### Validation

`BattleSection::problems` refuses: a first phase with a `when` or no moves, a later phase with none, `hp_below_pct` thresholds that do not fall phase by phase, a move with both or neither of `attack` and `spell`, `hits` outside `1..=8` or without `attack`, a zero `weight`, a `charge_line` without `charge`, an `ignore_mp` without `spell`, an enrage keyed on anything but `round`, an unknown summon, more than four summons in one phase, more than eight phases or twelve moves, and a duplicated immunity. Every `line` and `charge_line` must name a dialog line of the pack.

## Progression

```toml
xp_mul = 1.5
gold_mul = 1.25

[xp_curve]
kind = "banded"
bands = [{ from_level = 60, mul = 0.35 }, { from_level = 80, mul = 0.3 }]

[enemy_scaling]
from_level = 50
per_level = 0.02
max_mul = 1.8
scope = "pack"
rewards = true

[[level_rewards]]
level = 99
items = [{ item = { kind = "item", id = 237 } }]
character = 0
```

| Field | Effect |
|---|---|
| `xp_mul`, `gold_mul` | Scale every won battle's summed EXP (before the retail `3/4` share) and credited gold. |
| `xp_curve` | `retail`; `scaled { mul }`; `banded { bands }`, which scales retail's per-level steps from each band's `from_level`; `explicit { levels }`, 98 cumulative values for levels 2 to 99. |
| `enemy_scaling` | Above `from_level`, each level of the strongest party member present adds `per_level` to a stat multiplier, up to `max_mul`. |
| `level_rewards` | Items granted when a character first reaches `level`; `character` (roster slot) restricts it to one. |

Every curve must rise and stay within the record's `9,999,999` limit. The pack's curve replaces the tracker's table at activation and the previous one returns at deactivation; the Noa / Gala threshold corrections still apply on top of it.

Enemy scaling multiplies HP, MP, ATK, both defences, INT and SPD, and EXP and gold when `rewards` is set. It does not change AGL. AGL is the action gauge that a monster's swings use up, so scaling it would change the number of attacks in a turn. `scope = "pack"` applies to the pack's formations only; `scope = "all"` reaches retail fights too.

## Engine wiring

| Hook | Where |
|---|---|
| Activation, formation install, XP curve swap | `World::activate_expansion` / `deactivate_expansion` |
| Base monsters merged from the disc's monster archive at each scene entry | `SceneHost::merge_expansion_monsters` |
| Catalog change at battle entry (every wave's monsters), restored after the spoils | `World::enter_battle_from_formation`, `finish_battle`, `abandon_live_battle` |
| Wave arrivals | `World::expansion_seat_wave`, from the action SM's check for a defeated monster side (`BattleActionHost::reinforce_monster_wipe`) and `World::begin_battle_round` |
| Wave meshes | `battle_stage::stage_wave_monsters` (world half), the play window's `bind_wave_monsters`, the browser page's `bind_wave_monsters_web` |
| Encounter override | `World::on_field_step` |
| Spoils scaling, boss reward | `World::apply_battle_loot` |
| Level-up rewards | `World::apply_battle_xp` |
| Steal override | the death-spoils steal in `battle/steal_attack.rs` |
| Boss track | `World::swap_to_battle_bgm` |
| Battle stage, stage tint | `World::expansion_battle_stage`, read by `SceneHost::battle_stage_entry` / `battle_stage_scene` / `battle_stage_keeps_object_1` / `battle_stage_tint`; the tint is applied in `battle_stage::resolve_battle_stage` |
| Boss script pick | `World::expansion_boss_pick`, the top of `World::pick_monster_action`; a swing stream through `World::arm_monster_strike_budget` |
| Boss phase checks, summons | `World::expansion_boss_round_start`, from `World::begin_battle_round`; a mid-round summon from `World::cycle_battle_turn` |
| Last stand | `World::expansion_survives_lethal`, from `apply_battle_hp_delta` and `apply_combo_total` |
| Immunities, banner queue | `World::expansion_boss_frame`, before the battle frame marks dead actors |

A boss's `once` record is kept in the runtime (`BattleRuntime::cleared_bosses`) and is saved as tail record 1 of the save's expansion block ([`expansion-pack-quests.md`](expansion-pack-quests.md#saves)), so a beaten once-only boss stays beaten after a Load.

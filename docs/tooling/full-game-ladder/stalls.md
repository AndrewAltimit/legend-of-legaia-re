# Full-game ladder: how to read a stall

Part of [the full-game ladder](../full-game-ladder.md): what a stall line means, how to tell a
defect from bad luck, and the bosses and lifts that stall most often.

## Stall lines

Part B prints one table row per segment and a stall list. Each stall line explains the tier that
failed:

| Line shape | Meaning |
|---|---|
| `seed: ...` / `seed landed A in <mode>, milestone scene is B` | The resume failed, or did not land walking in the milestone's scene (tier 0). |
| `entry script never released: <holder> at <ctx> pc=.. op=..` | The script that has control - cutscene timeline, dialogue, spawned record - stayed on that instruction for the whole time allowed. |
| `hop A -> B: no walk-on door to B (...)` | Scene A's `0x3F` to B is carried by a talk, touch or scripted record; seating cannot trigger it, and no talk the ladder can find leads there. |
| `no walk-on door to B; talks that lead there did not leave: ...` | A talk whose record (or a record it spawns) names B ran, and the scene stayed. |
| `hop A -> B: no overworld portal to B installed (...)` | With the current flags, no portal to B was installed on the overworld; the portal set is printed. |
| `N door(s) to B, none fired: ...; sites: P2[r] gates FAIL: 0x.. clear` | The door record's C1 / C2 story gates (retail `FUN_8003BDE0`) refuse it; the failing flags are named. |
| `B is reached by an FMV hand-off from record(s) {(p, r)}` | The hop is a movie whose trigger record is not on a walk-on band. |
| `reach flag(s) 0x.. never set` | The target scene was reached but the beat that separates the milestones did not play. |
| `battle unresolved ...: action SM ctx[7]=0x.. <state> actor N` | The battle action state machine (retail `FUN_801E295C`) was in that state when the budget ended ([below](#an-unresolved-battle-parked-or-outlasted)). |
| `party wiped: ...` | The fighter lost. Equipment changes only on a boss retry (`pad (attempt N, element-E guards)`, see [the boss section](#a-boss-the-anchors-party-cannot-outlast)). |
| `no walkable path: the start's walk component ends N tiles short` | The lattice cannot reach the door from where the player stands, through the scene's teleports and object doors; a pad hop then tries a crossing scene. |
| `pad walk stalled at tile ..` | A path existed and the follower stopped making progress on it. |
| `PANIC: ...` | An engine panic, caught per segment. |

Under each failed seated segment, the ladder lists the flags that the next anchor has and the
engine never set, each with the disc sites that SET it (scene, partition, record) from the
system-flag census. This usually names the record to look at next.

<a id="an-unresolved-battle-parked-or-outlasted"></a>

## Unresolved battles

A `battle unresolved` line does not show that the engine froze. It prints the action state of the
tick on which the budget ran out, and the budget ends a fight 36 000 ticks after a foe last lost
HP ([Tick caps](fights.md#tick-caps)). The two HP totals in the line are current, and a fight that
is still trading blows can reach the cap too. A line that reads
`ctx[7]=0x70 ... no command session`, with the round phase at `Execute` and nothing pending, is
how any enemy cast looks in mid-action.

`LEGAIA_FGL_TRACE=1 LEGAIA_FGL_TRACE_HITS=1` separates the two cases, because it prints every
commit, every HP change and each round's party loss:

| Trace | Cause |
|---|---|
| no `[commit]` and no `[hit]` after some tick | the engine is parked |
| commits to the end, nearly all of them `Item` and `Spirit` | the hand cannot win; the fix belongs in what the fighter chooses |

<a id="a-pad-wipe-that-moves-with-an-unrelated-change"></a>

## Wipes that change with the random numbers

The pad tier is deterministic, but every random draw (the encounter step, the formation roll, the
escape roll, enemy targeting) comes from the one world rand stream, and so does any field system
that draws per frame. The fog spawner `FUN_801D629C`, for example, draws only once its region gate
passes. A change that alters how many draws happen before a fight therefore changes every later
fight. If a segment is seeded with a lone member near death and an empty bag, luck decides the
tier: a back attack plus one failed Run is a wipe.

So when a `party wiped` stall appears or disappears with a change that does not touch battle,
check the rand stream first:

1. Trace it with `LEGAIA_FGL_TRACE=1 LEGAIA_FGL_TRACE_HITS=1`. A back attack shows as an enemy hit
   before the party's first command, and the `[battle] start` line has the fight's opening
   formation and HP.
2. Run the segment under a spread of `LEGAIA_FGL_RNG_SEED` values and count the wipes. If the
   draws are retail's, the stall shows how fragile the route is and is not a regression.

### Example: `rim_elm_restored`

The fragility is usually a property of the anchor and not of the hand. This segment is seeded from
`player_steal_skeleton_banner`: Vahn alone at 17 of 219 HP, in mid-battle in a mist-era `dolk`
whose every region rolls (`0x142` clear), on the frame after his killing blow stole an **Incense**
from the skeleton. From that frame the hand burns the Incense before it sets out, no region rolls
between `dolk` and Rim Elm, and the pad tier clears on the default stream and on seeds 1..40.

`player_steal_skeleton_pre`, the frame before the steal resolves, holds the same SC block without
the Incense. Seeded from it the pad tier depends on luck: a pair of `map01` monsters out-speeds a
17-HP fleer and deals more than 17 in one round, whether or not the Run fails.

<a id="a-boss-the-anchors-party-cannot-outlast"></a>

## Bosses that the anchor's party cannot beat

When the next boss is too strong for the anchor's party, a pad segment that ends in a wipe is
played again from the same seed with better equipment. The main case is
`noaru_valley -> bio_castle`, which meets the third Songi fight on the walk out of `noaru`.

### Guard retry

A fight that forbids running counts as a boss fight. After the party is wiped in one, and before
it sets out again, the hand equips the bag's guard against that boss's element (passive
`0x1D + element`, record `+0x1D`) on every present member without one: Start, Equip, the member,
the third Goods row, the guard, Yes. The third row is the slot that a player needs least: against
Songi the Defender Chain's evasion, which Vahn and Noa carry second, is worth more than their
third-slot Wonder Amulet and Spirit Talisman.

| Retry | Rule |
|---|---|
| pad tier | reported as `pad (attempt N, element-E guards)`, or `pad (attempt N)` when there was no element to guard |
| seated tier | takes the same guard retry once, from the same seed, reported as `seated (element-E guards)` |
| after a wipe with the guard on, or with no boss element to guard | reloaded with a new random stream, advanced by an amount keyed on the attempt. This stands in for the time that a player spends on the game-over and card screens. Up to `PAD_WIPE_ATTEMPTS` (six) attempts in all, twice that in the continuous run |
| a boss that Stoned a member | Stone Guard instead of the element (below) |

The Jette fight on `jette_fortress_late -> noaru_valley` also needs it: a Dark 50000 HP boss that
the unguarded hand loses to at about half its HP, and beats once guarded. The seated pass meets it
too.

The pad heal outside battle enters the Items screen again while the party is below its line,
because a use's result closes the screen back to the root menu.

### Songi

Songi has 48000 HP, UDF `402` and INT `324`. The `PRO-04` party is level 31 with 1683..1956 HP;
the next anchor's save (`PRO-10`) holds the same party at 3090..3583 HP, and the play-time counter
advances about five hours between the two.

| Side | Damage |
|---|---|
| Gala | Gilium for about 3000, with a Magic Fruit when he cannot afford the next |
| Vahn and Noa, Fury-boosted | Miracle Arts for about 2400 a round |
| Songi's combo | 3..6 strikes of about 700 (ATK 477 with `x5/4` boss boost, power-28 swings, plus `HP/256` = 187 from its own pool) |
| Songi's special | a single 928-power hit of about 1300..1550 |
| Genocidal Cannon | about 1800 to each unguarded member, at or above what Vahn and Noa hold, and about 1000 to one with Dark Guard |

The terms of these rolls are read from the disassembly (the summon branch of `FUN_801DD0AC`, the
INT wrapper `FUN_801DD4B0`, the melee kernel `FUN_801EC3E4`). Most of Songi's turns drop one
member, and a Phoenix brings that member back at a quarter of its HP for the next turn to drop
again. Below half HP, on a turn for which its core picked a strike, Songi arms the cannon half the
time (`monster_ai`'s `0xB3` arm), and every turn from then on is the cannon for as long as its
3000 MP lasts.

Songi's element is Dark, the cannon goes through the resist-respecting wrapper, and the anchor's
bag holds 99 Ebony Jewels (Dark Guard, passive `0x23`: the finisher halves a Dark hit on its
wearer).

| Hand | Wins |
|---|---|
| without the guard | about one stream in five |
| guarded | about half |
| guarded, with the rules below | about three in five |

The remaining losses are in the cannon phase, where every turn is a party-wide hit. Songi
(SPD 196) usually acts ahead of the party (about 161), so a heal committed in a round lands after
that round's cannon. These rules follow:

- The heal arm ignores a biggest-hit-seen larger than a member's whole HP when it sizes "in
  danger". The combo still drops a full member, no heal outlasts that hit, and holding everyone
  near full spends the turns on items.
- Once the party-wide hit has landed two rounds running, it is the foe's every turn. One group
  heal is then queued each round while some member could not take two more of it, full HP or not.
- The second group heal of a round (the backup against a caster drawn behind the foe) is cast only
  with three members standing. Otherwise two healers deal nothing until the battle ends
  unresolved, which ends an attempt without the reload that a wipe gets.
- In a fight down to one foe, a member whose next attack takes off at least what the foe still
  holds attacks ahead of every heal, revive, item and stance. The attack is reckoned from the
  least that each of its attack kinds (a spell that it can still pay for, or an Arts entry that
  its gauge pays for now) dealt this battle.
- An Arts entry is counted only while the gauge pays for it (`ART_DEALT`), since the entry that a
  member types is the longest that its gauge pays for. Gala's eight-press entry takes 1000..2000
  off Che Delilas at a full gauge, and his five-press string at a gauge of 58 about 135.

Raising the heal line to four fifths of max HP, or handing out the Wonder Elixir (whose SPD share
moves a member ahead of Songi) in place of the Power Elixir, each wins on some streams and loses
others, so neither is a rule.

Any change to how long a cast runs also changes which streams win. Seating Gilium's creature on
the pass that drains PROT 0923's arm-3 countdown (`bgtz` at `0x801F6D9C` ahead of
`jal 0x801F19EC`) lands its damage `0x200 / 8` = 64 ticks later and shifts every later draw, with
each cast's damage unchanged. Measure a Songi stall across `LEGAIA_FGL_RNG_SEED` streams before
treating it as a regression.

### Zora and Stone

Zora (`taiku`, monster 169) alternates Darkness Typhoon with Glare, whose opposed INT roll
petrifies one member a cast
([battle-formulas.md](../../subsystems/battle-formulas.md#selector-9---opposed-int-roll-stone)).
The `0x5A` wipe scan counts a Stoned member as down, so the party is wiped with HP to spare once
the last member standing is turned (Noa at 661 beside two statues).

- The retry wears Stone Guard (passive `0x1A`, Stone Amulet; Master Guard, the Wonder Amulet,
  counts too) in the third Goods slot.
- Part C wears it from the first attempt on the stretch to `conkram_past` (`ZORA_STRETCH`), as a
  player who has met Zora does. A reload there takes a new random stream as any other.
- The fighter treats a member that cannot take its turn (Numb, Sleep, Stone, Faint) as out of the
  round: it is neither the "weaker healer" to whom a group heal is left nor a heal target.

<a id="lifts-that-ask-first"></a>

## Lifts with a question

`jouinb`, which the same segment crosses after Songi, joins its floors through three lifts: P2[6],
P2[7] and P2[8], each one partition-2 record laid on bands more than sixteen tiles apart. Stepped
on, a lift asks "ride?" (a two-way picker). Yes walks the party into the car and rides it to the
landing that the car flags `0x450` / `0x461` pick, and No walks the party a tile or three back off
the band. The planner does not route through a lift, since the car's position is story state that
the walk cannot read ahead, so the hand rides one only when a beat or a walk steps on its band.

A walk-beat onto P2[8]'s west band at (46, 99) can ride the party to the east pocket around
(108..113, 110..114). The pocket's only way out is the same lift's band at (108, 111), so every
later plan from there fails with `no walkable path`. When a hop fails that way, and the scene's
crossings and beats have not opened it, the hand rides out (`crossings::ride_out`):

1. It walks to the side of the nearest reachable lift band and presses onto it once. It must not
   press further: a walk that keeps its goal after the car sets the party down walks straight onto
   the far landing's band and rides back.
2. It answers the picker with the option that does not just step it back
   (`script_runner::ride_option`, live only during that ride).
3. It tries the hop again, up to `MAX_CROSS_OVERS` times per scene.

Whether a beat reaches the pocket at all depends on the random stream (the walks and fights before
it), so without this the stall would come and go with any change to battle timing. With it, the
segment keeps its `pad` tier on every stream of `LEGAIA_FGL_RNG_SEED` 1..32.

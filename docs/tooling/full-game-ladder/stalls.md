# Full-game ladder: how to read a stall

Part of [the full-game ladder](../full-game-ladder.md): reading a stall: unresolved battles, pad wipes, bosses the anchor cannot outlast, lifts.

Part B prints one table row per segment and a stall list. Each stall line is
one level down from the tier that failed:

| Line shape | Meaning |
|---|---|
| `seed: ...` / `seed landed A in <mode>, milestone scene is B` | The resume failed, or did not land walking in the milestone's scene (tier 0). |
| `entry script never released: <holder> at <ctx> pc=.. op=..` | The pad holder - cutscene timeline, dialogue, spawned record - parked on that instruction for a whole window. |
| `hop A -> B: no walk-on door to B (...)` | Scene A's `0x3F` to B is carried by a talk, touch or scripted record; seating cannot trigger it, and no talk the ladder can find leads there. |
| `no walk-on door to B; talks that lead there did not leave: ...` | A talk whose record (or a record it spawns) names B ran, and the scene stayed. |
| `hop A -> B: no overworld portal to B installed (...)` | The overworld seeder installed no portal to B under the live flags; the portal set is printed. |
| `N door(s) to B, none fired: ...; sites: P2[r] gates FAIL: 0x.. clear` | The door record's C1 / C2 story gates (retail `FUN_8003BDE0`) refuse it; the failing flags are named. |
| `B is reached by an FMV hand-off from record(s) {(p, r)}` | The hop is a movie whose trigger record is not on a walk-on band. |
| `reach flag(s) 0x.. never set` | The target scene was reached but the beat that separates the milestones did not play. |
| `battle unresolved ...: action SM ctx[7]=0x.. <state> actor N` | The battle action state machine (retail `FUN_801E295C`) sat in that state for the whole budget. |
| `party wiped: ...` | The fighter lost. It heals, casts, enters arts and guards a two-round cadence's heavy round. Equipment changes only on a boss retry (`pad (attempt N, element-E guards)`, see [the boss section](#a-boss-the-anchors-party-cannot-outlast)). |
| `no walkable path: the start's walk component ends N tiles short` | The lattice cannot reach the door from where the player stands, through the scene's teleports and object doors; a pad hop then tries a crossing scene. |
| `pad walk stalled at tile ..` | A path existed and the follower stopped making progress on it. |
| `PANIC: ...` | An engine panic, caught per segment. |

Under each failed seated segment, the ladder lists the flags the next anchor
has that the engine never set, each with the disc sites that SET it
(scene, partition, record) from the system-flag census. That is the "which
flag was never set" answer, and usually names the record to look at next.

## An unresolved battle: parked or outlasted

A `battle unresolved` line prints the action state the fight was in on the
tick the budget ran out, which is not evidence the state machine sat there.
A stall whose line reads `ctx[7]=0x70 ... no command session` with the round
phase at `Execute` and nothing pending is what any enemy cast looks like
mid-action. The budget ends a fight 36 000 ticks after a foe last lost HP
([Tick caps](fights.md#tick-caps)), so the two HP totals in the line are current, and
a fight that is still trading blows reaches it as readily as one that froze.

`LEGAIA_FGL_TRACE=1 LEGAIA_FGL_TRACE_HITS=1` settles which: it prints every
commit, every HP change and each round's party loss. A parked engine shows
no `[commit]` and no `[hit]` after some tick; a hand that is outlasted shows
commits to the end, nearly all of them `Item` and `Spirit`. The second is
the fighter's policy, and the fix belongs in what it chooses.

## A pad wipe that moves with an unrelated change

The pad tier is deterministic, but every random draw it meets - the
encounter step, the formation roll, the escape roll, enemy targeting - comes
off the one world rand stream, and so does any field system that draws per
frame (the fog spawner `FUN_801D629C` draws only once its region gate
passes). A change that alters how many draws happen before a fight -
gating a fog region off, say - deals every later fight a different hand.
Where a segment is seeded with a lone member near death and an empty bag,
that hand decides the tier: a back attack plus one caught Run is a wipe.

So a `party wiped` stall that appears or disappears with a change that does
not touch battle is first a rand-stream question. Trace it with
`LEGAIA_FGL_TRACE=1 LEGAIA_FGL_TRACE_HITS=1` (each HP change with its actor
and action state): a back attack shows as an enemy hit before the party's
first command, and the fight's opening formation and HP read off the
`[battle] start` line. If the draws are retail's, the move is the route's
fragility, not a regression.

`LEGAIA_FGL_RNG_SEED` measures that fragility directly: run the segment
under a spread of seeds and count the wipes. `rim_elm_restored` shows
what such a fragility usually is: a property of the anchor rather than of
the hand. The segment seeds from `player_steal_skeleton_banner`: Vahn alone
at 17 of 219 HP, mid-battle in a mist-era `dolk` whose every region rolls
(`0x142` clear), on the frame after his killing blow stole an **Incense**
from the skeleton. Its sibling `player_steal_skeleton_pre`, the frame
before the steal resolves, holds the same SC block without the Incense, and
seeded from it the pad tier is a draw: a pair of `map01` monsters
out-speeds a 17-HP fleer and deals more than 17 in one round whether the
Run is caught or not. Walking straight out clears on 23 of 30 dealt
streams, fighting every encounter instead on 13 of 21, and the one rest in
reach, `dolk` P2[9] (the bed behind the inn's stair door), wipes on 14 of
21 on the way there. From the post-steal frame the hand burns the Incense
before it sets out, no region rolls between `dolk` and Rim Elm, and the
pad tier clears on the default stream and on seeds 1..40 alike.

## A boss the anchor's party cannot outlast

`noaru_valley -> bio_castle` meets the third Songi fight (48000 HP, UDF
`402`, INT `324`) on the walk out of `noaru`. The hand's damage is not the
gap: Gala casts Gilium for about 3000 and drinks a Magic Fruit when it
cannot afford the next, and Vahn and Noa, Fury-boosted, type their Miracle
Arts for about 2400 a round. Every term of those rolls, and of Songi's, reads
off the disassembly (the summon branch of `FUN_801DD0AC`, the INT wrapper
`FUN_801DD4B0`, the melee kernel `FUN_801EC3E4`).

The `PRO-04` party is level 31 with 1683..1956 HP. Songi's turn is a
3..6-strike combo of about 700 a strike (ATK 477 with `x5/4` boss boost,
power-28 swings, plus `HP/256` = 187 off its own pool) or a single
928-power special of about 1300..1550, so most of its turns drop one member,
and a Phoenix brings that member back at a quarter of its HP for the next
turn to drop again. Below half HP, on a turn its core picked a strike, it
arms Genocidal Cannon half the time, and from then on every turn is the
cannon - about 1800 to each member, more than Vahn or Noa holds - for as
long as its 3000 MP lasts. The next anchor's save (`PRO-10`) holds the same
party at 3090..3583 HP. Unequipped, the hand beats Songi on 2 of 10 dealt
streams.

What a player does after that game over is equip for the fight. Songi's
element is Dark, the cannon goes through the resist-respecting wrapper, and
the anchor's bag holds 99 Ebony Jewels (Dark Guard, passive `0x23`: the
finisher halves a Dark hit on its wearer). So a pad segment that ends in a
party wiped by a boss (a fight that forbids running) is played once more
from the same seed, and before it sets out the hand equips the bag's guard
against that boss's element (passive `0x1D + element`, record `+0x1D`) on
every present member without one: Start, Equip, the member, the third Goods
row, the guard, Yes. The third row is the slot a player keeps the least for:
against Songi the Defender Chain's evasion, which Vahn and Noa carry second,
is worth more than their third-slot Wonder Amulet and Spirit Talisman, and
equipping the jewel there instead of over the chain wins on more streams.
The strike combo still drops a full member, so the heal arm ignores a
biggest-hit-seen larger than a member's whole HP when it sizes "in danger":
holding everyone near full against a hit no heal outlasts had the guarded
hand spending most turns on items.

A boss that **Stoned** a member is guarded against the stone instead of its
element. Zora (`taiku`, monster 169) alternates Darkness Typhoon with Glare,
whose opposed INT roll petrifies one member a cast
([battle-formulas.md](../../subsystems/battle-formulas.md#selector-9---opposed-int-roll-stone)),
and the `0x5A` wipe scan counts a Stoned member as down: the party wipes
with HP to spare once the last member standing is turned (Noa at 661 beside
two statues). The reload wears Stone Guard (passive `0x1A`, Stone Amulet;
Master Guard, the Wonder Amulet, counts too) in the third Goods slot. The
fighter also treats a member that cannot take its turn (Numb, Sleep, Stone,
Faint) as out of the round: it is neither the "weaker healer" a group heal
is left to nor a heal target - the hand once left Spoon to a Stoned Gala
for two rounds while Typhoon took Vahn and Noa from 791 and 717. From the
seed-5 run's own `zora_castle` checkpoint the stretch clears on 9 of 9
dealt streams (14 reloads) where it cleared on 6 of 9 (32 reloads) before.

Part C does not wait to lose to her: the stretch to `conkram_past` wears the
Stone guard from its first attempt (`ZORA_STRETCH`), as a player who has met
her does, and a reload there deals a new hand as any other. Met without it,
seed 7's party wiped with `595` of `22422` left and seven members downed; its
guard retry on the same deal won in nine rounds, and worn from the start the
fight is won first time on seed 7 and on the default deal (ten rounds each).

Guarded, the hand still beats Songi only about half the time. The losses
are the cannon phase: below half HP Songi arms its party-wide cast
(`monster_ai`'s `0xB3` arm, on a physical-strike turn) and every turn after
is that cast, about 1300 a member unguarded; Songi (SPD 196) usually acts
ahead of the party (about 161), so a heal committed in a round lands after
that round's cannon. Raising the heal line to four fifths of max HP, or
handing out the Wonder Elixir (whose SPD share moves a member ahead of
Songi) in place of the Power Elixir, each win on some streams and lose
others. So a wipe after the guard retry, or a wipe with no boss element to
guard, is reloaded again with a fresh hand - the rand stream advanced by an
amount keyed on the attempt, standing in for the time a player spends on the
game-over and card screens - up to `PAD_WIPE_ATTEMPTS` (six) attempts in all, twice that in the continuous run. The
anchor itself points the same way: the playthrough's play-time counter
advances about five hours between `PRO-04` (`noaru`) and `PRO-10`
(`jouind`), over which the party's HP nearly doubles.

Three reads keep the cannon phase from being lost on the turn order. Once
the party-wide hit has landed two rounds running, the hit is the foe's every
turn, and one group heal is queued each round while some member could not
take two more of it, full HP or not: the hand that healed only once members
read low healed one round, swung with all three the next, and the cannon
that opened the round after dropped two members at once. The second group
heal a round (the backup against a caster drawn behind the foe) is cast only
with three members standing: with one member down, Noa and Gala cast Spoon
side by side round after round and dealt nothing until the battle stalled
out unresolved, which ends an attempt without the reload a wipe gets. And in
a fight down to one foe, a member whose next attack takes off at least what
the foe still holds swings ahead of every heal, revive, item and stance,
reckoned from the least each of its attack kinds (a spell it can still pay
for, or an Arts entry its gauge pays for now) dealt this battle: a lone Gala at
full HP revived Vahn into Songi's next strike round after round with Songi at
366 HP. An Arts entry is counted only while the gauge pays for it (`ART_DEALT`),
since the entry a member types is the longest its gauge pays for: Gala's
eight-press entry took 1000..2000 off Che Delilas at a full gauge, and read off
that measure at a gauge of 58 he swung for the kill into Che's special
unguarded, typed the five-press string the gauge allowed for 135, and fell with
Che at 274 of 12000. Together they
take the guarded hand from about two Songi wins in five to about three in
five.

Which hand the default stream deals moves with any change to how long a cast
runs: seating Gilium's creature on the pass that drains PROT 0923's arm-3
countdown (`bgtz` at `0x801F6D9C` ahead of `jal 0x801F19EC`) lands its
damage `0x200 / 8` = 64 ticks later and shifts every later draw, with each
cast's damage unchanged. A Songi stall that comes and goes with such a change
is the hand, not the port: measure it across `LEGAIA_FGL_RNG_SEED` streams
before reading it as a regression.

The pad heal outside battle re-enters the Items screen while the party is
still below its line: a use's result closes the screen back to the root
menu, and a hand that stopped there walked on with one member healed and
another at 1% of its HP into the `jouina` encounter that wiped it.

A retry is reported as `pad (attempt N, element-E guards)`, or `pad (attempt N)`
when there was no element to guard. The Jette
fight on `jette_fortress_late -> noaru_valley` is the same shape: a Dark
50000 HP boss the unguarded hand loses at about half its HP, and wins once
guarded. It is met in the **seated** pass too, so the seated pass takes the
same guard retry - once, from the same seed - and reports it as `seated
(element-E guards)`; unguarded, that one hand decided the segment's
`progresses` and `pad` tiers together, and any change to how long a battle
action runs moved it.

## Lifts that ask first

Past Songi the same segment crosses `jouinb`, whose floors join through
three lifts: P2[6], P2[7] and P2[8], each one partition-2 record laid on
bands more than sixteen tiles apart. Stepped on, a lift asks "ride?" (a
two-way picker); Yes walks the party into the car and rides it to the
landing the car flags `0x450` / `0x461` pick, and No walks the party a tile
or three back off the band. The planner does not route through a lift,
since where the car stands is story state the walk cannot read ahead, so
the hand rides one only when a beat or a walk steps on its band.

A walk-beat onto P2[8]'s west band at (46, 99) can ride the party to the
east pocket around (108..113, 110..114). The pocket's only way out is the
same lift's band at (108, 111), so every later plan from there fails with
`no walkable path`. When a hop fails that way and the scene's crossings
and beats have not opened it, the hand rides out (`crossings::ride_out`):
it walks to the nearest reachable lift band's side, presses onto it once,
and answers the picker with the option that does not just step it back
(`script_runner::ride_option`, live only during that ride). It then tries
the hop again, up to `MAX_CROSS_OVERS` times per scene. Pressing once and
no further matters: a walk that kept its goal after the car set the party
down walked straight onto the far landing's band and rode back.

Whether a beat reaches the pocket at all depends on the dealt stream (the
walks and fights before it), so this stall comes and goes with any change
to battle timing. Over the default stream and `LEGAIA_FGL_RNG_SEED` 1..32,
the stranded hand lost `noaru_valley -> bio_castle`'s `pad` tier on 10 to
13 of the 33, a different set whenever battle timing moved; riding out, it
loses none.

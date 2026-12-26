# Full-game ladder: the continuous run

Part of [the full-game ladder](../full-game-ladder.md): what a cold New Game run exercises, its budget, the carried-state diff and later starts.

Every seeded segment starts from the retail save taken at its milestone, with the party, bag and
gold that a retail player had there. That tests each stretch's doors and scripts. It does not
show whether a party from the engine's own run would be strong enough there.

Part C (`part_c_continuous_run`,
[`full_game_ladder/continuous.rs`](../../../crates/engine-shell/tests/full_game_ladder/continuous.rs))
tests that. It starts one session with `start_new_game` and plays the pad pass toward each
milestone in turn, without seeding again:

- The story state comes from the engine from the first frame. The next anchor's flags are used
  only to choose the route in the beats pass. Nothing from an anchor's party or bag is used.
- At each milestone the run takes the engine's own save (`World::save_full`). After a party wipe
  it reloads that save, as a player would, with the pad tier's guard retry and twice its reload
  allowance (a boss-door stretch counts its own; see [a milestone reached with a fight
  committed](#a-milestone-reached-with-a-fight-committed)). It also reloads, at most twice a
  stretch and with a different random stream, when a walk stalls with nothing holding the player.
  Every reload is counted in the headline and named in the trace (`[reload]`).
- It stops at the first milestone it cannot reach and prints the stall.

The score is `[continuous] reached` in the baseline, the number of milestones reached in order.
The difference between that and the segmented headline shows how much of each stretch's pass
depends on a retail player's party.

## What a continuous run exercises that a seeded one cannot

A seeded segment starts from state that retail wrote, so it never tests what the engine would have
had to write before that point. Only the continuous run tests these:

- **Scripted grants.** A flag, item or equipment change made by an earlier scene's script is in
  every later anchor, whether or not the port runs the op correctly. Op `0x3B` (`SET_EQUIP_SLOT`,
  which equips a Ra-Seru and advances its stage) is an example: every seed already wears the
  Ra-Seru.
- **Joins after a reload.** A member who joins takes a level-1 record from the SCUS starting-party
  template. A seeded save already has all four records, because retail's New Game seeds them, so
  its joins never read the template. A run that reloads its own save has only the members who have
  joined, and does.
- **The pause menu's commits.** The seeded hand opens the Equip screen only to guard against a
  boss's element. A hand that wears what it finds also uses the Best Equipment row.
- **Growth.** Levels, gold and the bag are what the run earned. The seeded passes flee every
  random encounter; a run that did so would reach its first boss at level 1.
- **The shop screen.** No seeded pass talks to a merchant. A hand that buys goes through the
  merchant's op `0x49`, the buy list, the quantity stepper and the equipment recipient picker, and
  returns to the same counter later. The picker's rows are the present party in party-list order
  (`FUN_801DB380`), and the talk waits on the shop op until the screen closes.
- **The Point Card.** A run that opens Rim Elm's chest holds the card from chapter 1 on, so every
  purchase runs the accrual and its message ([how the continuous hand plays](continuous-hand.md)).
- **Captured Seru.** A party that fights learns Seru magic and casts it in rounds where another
  member may strike first. A cast queued at a monster that has since died goes through the turn
  picker's dead-target redirect (`FUN_801DB124`'s Magic arm), as a strike does.

## Budget

A stretch has the pad segment's walking budget, a quarter of it again per waypoint (the stretch to
Nivora has eight: `doman` twice, Uru Mais three times and its three dreams), and four times its
battle allowance, because this hand fights where the other flees. The hop budget counts only hops.
Arrival passes, and the scripted rides that rests and outings come back on (`retock`'s inn plays
the dream and returns), count against the frame budget instead; otherwise a stretch that trains on
the way (`dohaty` to `kor5`) would run out of hops on the right route.

## The carried-state diff

Under `LEGAIA_FGL_TRACE` the run prints, at each milestone and at the stall, its own state beside
the retail anchor's: each member's level, XP, HP, MP and equipment bytes, the present party, gold
and the bag, then the flags that only one side holds. This shows whether a stall is an engine
defect or a weak party:

| The diff shows | Reading |
|---|---|
| An equipment byte or bag item that retail has and the engine never got | A scripted grant: find the op that writes it in the scene between the two anchors. |
| A member present in the roster with no record line (zero max HP) | A member who joined without a template row. |
| Lower level and XP, same equipment | Too little training: the hand fled, or the fights gave nothing. |
| Flags the anchor has and the engine lacks | Beats that the retail player played and the hand did not; optional ones (a chest, a talk) show here too. |
| Flags the engine has and the anchor lacks | A beat that the retail player had not played yet, or a flag that stays set. |

Some chapter-1 anchors have cheat-seeded parties (three members before the story joins them, a
full bag), so use a line of the retail side as evidence only where the next anchor agrees with it.

## A milestone reached with a fight committed

A milestone can be reached between a record's `3E FF` and the fight it commits. `jouine` P2[5] is
the arrival cutscene and commits Cort, and the milestone `cort_chamber` is reached on arrival,
before the battle intro runs (`World::field_scripts_held_for_battle`). A save there would hold the
flags that the record set after the op but not the fight, so a reload would put the party on the
epilogue's walk-on band (`jouine` P2[2]) with Cort unbeaten.

No player can save on that frame, so the run keeps its earlier save. A wipe afterwards reloads
that one and plays the stretches between again, with the failing stretch's attempts carried over.
The scene is remembered as one whose door leads to a boss, and the spine marks the known one
(`arrival_fight = true` on `cort_chamber`). A hop into such a scene is prepared (`pad_ready`): the
last chest's gear on, a rest close by, and then full HP and MP from the bag, because the fight
starts as the door lands.

This matters for Cort because his first party-wide attack takes about 2500 a member (a `0x70` hit
on all three seats). A party that arrives at three fifths loses two members and wipes while
reviving them; a full party survives it.

### Reloads at a boss door

A stretch that starts at such a milestone is a boss-door stretch and counts its reloads
separately. A wipe before the boss falls uses the stretch's own allowance
(`BOSS_DOOR_WIPE_ATTEMPTS`, never below the shared one). Once a fight that forbids running ends
with the party standing (`BOSS_WON`), a failure on the walk after it uses a fresh allowance. The
headline prints the boss-door reloads beside the total
(`N reload(s) of its own saves (M at boss doors)`), and the trace prints a `[boss door]` line for
each.

The outcome against Cort depends more on the random stream than any other fight, so a change to
monster targeting, the seat hides or status procs shows up in that count and leaves the rest of
the run's allowance alone. Each reload's stream still depends on the stretch's total attempt
count, so a run that never reaches a limit plays the same frames.

### The walk to the door

Most wipes at that door happen on the way to it. `jouind`'s Puera triples (F19, three 2000-HP
casters) can wipe a party at seven tenths of its HP before Cort is met. A stretch whose milestone
is a boss door (`BOSS_LEAD_IN`) therefore flees the random encounters on the way, as a scene with
a staged fight does (`SAVING_FOR_BOSS`). It sets out healed to full from the restoratives beyond
the boss's reserve, without field casts (`lead_in_heal`), and `pad_ready` tops it up at the door
with the reserve and the MP.

A party with nothing left to heal with and less than nine tenths of its HP flees random foes that
hold more HP than it does (`worth_fighting`): `concnow`'s F4 after Zora (3600 and 2000 HP) can
take such a party to a quarter of its HP in one round.

On the road, and in any scene whose rests no longer work, the bag spends only what it holds above
the reserve, except for a member under a quarter of its HP.

Fleeing has a cost. The escape roll is retail's (`FUN_801E791C`, party `1.5 x SPD` against the
foes' `SPD`, both raised by missing HP), so several failed attempts can wipe a full party. Played
to the credits from each seed's own `bio_castle` save on three random streams each, it cost fewer
reloads, with a smaller worst case, than fighting or healing to full first.

The triples cast Death Game, where three of the four cards mean that the victim falls. The player
steers the pick whoever cast it, so the fighter follows the one good card through the shuffle and
moves the pointer onto it. The pointer reads the pad once per pass, on one tick of each two- or
three-tick battle frame, so the fighter holds each press for four ticks; a one-tick press can miss
that tick every time ([the Death Game
pad](../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0957-death-game)).

## A later start

`LEGAIA_FGL_CONTINUOUS_FROM` seeds the run once from a later milestone's anchor. Its first stretch
is the seeded pad pass played by the continuous hand. Every stretch after it starts where the
engine's own run arrived, at the scene's door and not where the retail save was taken, so compare
a stall on a second stretch with the anchor's position before its flags:

| The stall shows | Reading |
|---|---|
| The milestone was reached in a second or two and the next hop has no path | A `scene` milestone reached on arrival: the stretch's story lies deeper in the scene and the cheapest route walks back out. The start scene becomes a waypoint of the next milestone. |
| A reach band or a door a walk component short, in a dungeon the seeded segment starts inside | The way through is a link the planner does not model (a pad, a ride, a switch). |
| `party wiped` on a boss the seeded segment beats | The party the run carried in: levels, MP spent on the way, what it wears. |
| `battle unresolved` with no `[commit]` and no `[hit]` to the end | The engine parked: read the action state and the last commits. |

Only the last is clearly an engine defect. The flags that a run holds and its anchor lacks mostly
depend on position: the entry scripts' zone and camera bands (`garmel` P1[0] keeps
`0x527`..`0x52E` and `0x19D`..`0x1A5` for where the player stands). `LEGAIA_FGL_SITES` names the
record behind any other.

[`scripts/ci/play-depth.py`](../../../scripts/ci/play-depth.py) prints this
figure beside the retail-compare image floor, from the committed baselines.

# Full-game ladder: the continuous run

Part of [the full-game ladder](../full-game-ladder.md): what a cold New Game run exercises, its budget, the carried-state diff and later starts.

Every segment above starts from the retail save taken at its milestone, so
it plays with the party, bag and gold a retail player had there. That scores
each stretch's doors and scripts. It does not say whether the engine's own
run *arrives* at a stretch able to clear it - with the levels it earned,
what it bought, what it still holds.

Part C (`part_c_continuous_run`,
[`full_game_ladder/continuous.rs`](../../../crates/engine-shell/tests/full_game_ladder/continuous.rs))
asks that. It seeds one session with `start_new_game` and plays the pad
pass toward each milestone in turn, never re-seeding:

- The story state is the engine's from the first frame. The next anchor's
  **flags** still steer the beats pass - they are route knowledge - but
  nothing of an anchor's party or bag reaches the session.
- At each milestone reached it takes the engine's own save
  (`World::save_full`). After a party wipe it reloads that save, as a
  player would, with the same guard retry the pad tier has and twice its
  reload allowance (a boss-door stretch counts its own; see
  [a milestone reached with a fight committed](#a-milestone-reached-with-a-fight-committed)). A walk that stalls with nothing holding the player (no
  script, the stall's next cell open) reloads it too, at most twice a
  stretch, on another hand of the stream: a corridor that wedged one deal
  of the dice is a reload for a player, not the end of the game. Every
  such reload is counted in the headline's reloads, and the trace names it
  (`[reload]`).
- It stops at the first milestone it cannot reach and prints the stall.

Its score is `[continuous] reached` in the baseline: the count of
milestones reached in order. The distance between that and the segmented
headline is the measurement - how much of each stretch's pass rests on
arriving with a retail player's party.

## What a continuous run exercises that a seeded one cannot

A seeded segment starts from state retail wrote, so anything the engine
would have had to write itself before that point is never asked of it. The
continuous run is the only pass in which those writes are load-bearing:

- **Scripted grants.** A flag, an item or an equipment change an earlier
  scene's script makes is in every later anchor, whether or not the port
  runs the op correctly. Op `0x3B` (`SET_EQUIP_SLOT`, how a Ra-Seru is put
  on and grows a stage) is the case in point: a port that mis-applied it
  still passed every segment, because each seed already wore the Ra-Seru.
- **Joins after a reload.** A member who joins takes a level-1 record from
  the SCUS starting-party template. A seeded segment's save already carries
  all four records (retail's New Game seeds them), so the join never reads
  the template. A run that reloads its own save, whose roster holds only
  the members who have joined, does - in a session where no New Game ran.
- **The pause menu's commits.** The seeded pad hand opens the Equip screen
  only to guard a boss's element. A hand that has to wear what it finds
  uses the Best Equipment row on top of the single-slot confirms.
- **Growth.** Levels, gold and the bag are whatever the run earned. The
  seeded passes flee every random encounter, which costs them nothing; a
  run that does the same reaches its first boss at level 1.
- **The shop screen.** No seeded pass talks to a merchant. A hand that buys
  drives the merchant's op `0x49` through the talk that reaches it, the buy
  list, the quantity stepper and the equipment recipient picker, and comes
  back to the same counter later. The picker's rows are the present party
  in party-list order (`FUN_801DB380`), and the talk parks on the shop op
  until the screen closes, then resumes past it.
- **The Point Card.** A run that opens Rim Elm's chest buys with the card
  held from chapter 1 on, so every purchase runs the accrual and the toast
  ([how the continuous hand plays](continuous-hand.md)).
- **Captured Seru.** A party that fights learns Seru magic and casts it, in
  rounds where another member's strike may land first: a cast queued at a
  monster that has since died goes through the turn picker's dead-target
  redirect (`FUN_801DB124`'s Magic arm) like a strike does.

## Budget

A stretch has the pad segment's walking budget, a quarter of it again for
each waypoint (the stretch to Nivora has eight: `doman` twice, Uru Mais
three times and its three dreams), and four times its battle allowance: this hand takes the fights it can win, so a stretch's battles
run long past the fleeing hand's. Its hop budget counts hops only: a
scene's arrival pass and the scripted rides its rests and outings come back
on (`retock`'s inn plays the dream and returns) are bounded by the frame
budget instead, or a stretch that trains on the way (`dohaty` to `kor5`)
runs out of hops on the right route.

## The carried-state diff

Under `LEGAIA_FGL_TRACE` the run prints, at each milestone reached and at
the stall, the engine's own state beside the retail anchor's for the same
milestone: each member's level, XP, HP, MP and equipment bytes, the present
party, gold and the bag, then the flags each side holds that the other does
not. It is the instrument that tells an engine defect from a weak party:

| The diff shows | Reading |
|---|---|
| An equipment byte or bag item retail holds and the engine never gained | A scripted grant: find the op that writes it in the scene the anchors bracket. |
| A member present in the roster with no record line (zero max HP) | A join that found no template row. |
| Lower level and XP, same equipment | Growth: the hand fled or the fights paid nothing. |
| Flags the anchor has and the engine lacks | Beats retail played that the hand walked past; optional ones (a chest, a talk) show here too. |
| Flags the engine has and the anchor lacks | A beat retail had not played yet, or a latch. |

Chapter-1 anchors come from several sessions, some with cheat-seeded
parties (three members before the story joins them, a full bag), so a line
of the retail side is evidence only where the next anchor agrees with it.

## A milestone reached with a fight committed

A milestone can be reached between a record's `3E FF` and the fight it
commits: `jouine` P2[5] is the arrival cutscene, it commits Cort, and the
milestone (`cort_chamber`, reached on arrival) holds while the battle
intro has yet to run (`World::field_scripts_held_for_battle`). A save there
carries the flags the record set past the op but not the fight, and a
reload of it seated the party on the epilogue's walk-on band
(`jouine` P2[2]) with Cort unbeaten. No retail player saves on that frame,
so the run keeps the save it already had, and a wipe after it reloads that
earlier save and plays the stretches between again, each as itself, with
the failing stretch's attempts carried over. The scene is remembered as one
whose door leads to a boss - and the spine marks the one it knows of
(`arrival_fight = true` on `cort_chamber`), route knowledge like the
waypoints, so the first visit is ready too - and a hop into it goes through ready
(`pad_ready`: the last chest's gear on, a rest close by), and then full on
HP and MP from the bag, since the fight starts as the door lands.

Cort is the case. Its first turn of party-wide damage is about 2500 a member
(a `0x70` hit on all three seats; its MP falls 100 a cast and 255 for
Doomsday, as the boss table lists), and a party that walks in from
`jouind`'s fights at three fifths loses two members to it. The hand then
spends every turn reviving one member at a quarter HP into Cort's next
strike, and wipes. The reload walks in full: the same cast (2700..3100 a
member on that stream, the guard against Cort's element byte `7` worn or
not) leaves every member standing, and the bag heals between casts. That
is the hand's first sight of the fight, not an engine fault the trace
shows.

The stretch that starts at such a milestone is a **boss-door stretch**, and
it counts its reloads apart. A wipe before the boss falls draws on the
stretch's own allowance (`BOSS_DOOR_WIPE_ATTEMPTS`, never below the shared
one); once a fight that forbids running ends with the party standing
(`BOSS_WON`), a failure on the walk after it draws on a fresh allowance of
its own. The headline prints the boss-door reloads beside the total
(`N reload(s) of its own saves (M at boss doors)`), and under
`LEGAIA_FGL_TRACE` each one prints a `[boss door]` line with the attempts
lost to the boss and after it. Cort is the fight whose win depends most on
the deal - any change to monster targeting, the seat hides or status procs
moves how many goes it takes - so a change there reads in that count and
leaves the rest of the run's allowance alone. The split only moves the
limits: the re-deal on each reload is still salted by the stretch's total
attempt count, so a run that never reaches a limit plays the same frames.

Most of what re-deals at that door is the walk to it, not the boss. The
stretch that ends at `cort_chamber` starts from the `jouind` save with the
party as it arrived, and `jouind`'s Puera triples (F19, three 2000-HP
casters) wiped a party at seven tenths of its HP and left a member at 1 HP
from full; each wipe reloaded the stretch before Cort was met. A stretch
whose milestone is a boss door (`BOSS_LEAD_IN`) therefore runs from the
random encounters on the way, as a scene with a staged fight of its own
does (`SAVING_FOR_BOSS`), and the party meets the door with what the walk
left it, which `pad_ready` then tops up. It sets out healed to full, from the
restoratives the bag holds beyond the boss's reserve and with no field cast
(`lead_in_heal`): the top-up at the door spends the reserve and the MP, and a
heal that spent them before the walk traded fewer walk-in reloads for more
of Cort's.

A party with nothing left to heal with, in the bag or in MP for a group heal, and short of nine tenths of its HP runs from
random foes that hold more HP than it does (`worth_fighting`). `concnow` after Zora is where that bites: its F4 (3600 and
2000 HP) took such a party from 3670 HP to 1063 in one round, and the wipe replayed Zora's castle with it.

On the road the bag spends only what it holds above that reserve, and so does
any scene whose rests no longer work, except for a member under a quarter of
its HP: the reserve is for a fight the party still has to reach. `concnow`
after Zora held its last nine heals while the road's fights took Vahn to 380
of 1973 and Noa to 200 of 1757, and the party wiped with five Healing Fruits
in the bag.

The triples' cast is Death Game, and their deal is stacked: three of the four
cards are "the victim falls". The player steers the pick whoever cast it, and
the fighter follows the one good card through the shuffle and walks the pointer
onto it. The pointer reads the pad once a pass, one tick of each two- or
three-tick battle frame, so the fighter holds each press for four ticks: the
one-tick press it gives a command window could miss that tick every frame. It
did, until the engine built the pass's press from the held pad (see
[the Death Game pad](../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0957-death-game)):
read as the per-tick edge, a press that did not begin on the pass's own tick
was lost, the pointer stood still, and the timer took the leftmost card.

Running is not free: the escape roll is retail's (`FUN_801E791C`, party
`1.5 x SPD` against the foes' `SPD`, both raised by missing HP), and one
deal met a Puera triple with a string of failed runs that wiped a full
party it never struck back at. The policy was
chosen by measurement, resuming the stretch from each seed's own
`bio_castle` save on three deals apiece and playing it to the credits:
fighting as before, running, and healing to full at the stretch's start
and fighting. Running cost the fewest reloads and the smallest worst case.
Fighting lost to Cort himself the most often; healing first lost the most
often on the walk.

## A later start

`LEGAIA_FGL_CONTINUOUS_FROM` seeds the run once from a later milestone's
anchor. Its first stretch is the seeded pad pass played by the continuous
hand; every stretch after it starts where the engine's own run arrived,
which is the scene's door rather than the spot the retail save was taken
at. A stall on a second stretch is therefore read against the anchor's
position before its flags:

| The stall shows | Reading |
|---|---|
| The milestone was reached in a second or two and the next hop has no path | A `scene` milestone reached on arrival: the stretch's story lies deeper in the scene and the cheapest route walks back out. The start scene becomes a waypoint of the next milestone. |
| A reach band or a door a walk component short, in a dungeon the seeded segment starts inside | The way through is a link the planner does not model (a pad, a ride, a switch). |
| `party wiped` on a boss the seeded segment beats | The party the run carried in: levels, MP spent on the way, what it wears. |
| `battle unresolved` with no `[commit]` and no `[hit]` to the end | The engine parked: read the action state and the last commits. |

Only the last is an engine defect on its face. The flags a run holds that
its anchor lacks are mostly positional - the entry scripts' zone and camera
bands (`garmel` P1[0] keeps `0x527`..`0x52E` and `0x19D`..`0x1A5` for
where the player stands) - and `LEGAIA_FGL_SITES` names the record behind
any that is not.

[`scripts/ci/play-depth.py`](../../../scripts/ci/play-depth.py) prints this
figure beside the retail-compare image floor, from the committed baselines.

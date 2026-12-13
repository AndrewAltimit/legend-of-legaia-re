# Full-game ladder: errands, bosses and rests

Part of [the full-game ladder](../full-game-ladder.md): an errand the story waits on, arriving at a boss, a rest that stops resting, a closed counter.

## An errand the story waits on

A stretch can wait on an item the party has to buy. `kor`'s guard dogs
(P1[9] / P1[10]) stand in the `korb2` doorway until `0x40A`, which `kor`
P2[10] raises; the Sage's Gate (`kor` P1[13]) spawns it once all eight of
`koin2`'s Sage's Treasure Chests (P1[8..15]) have raised `0x40B..0x412`, and
each chest raises its flag only when it is handed a Soru Bread: it asks the
bag with `4C DC B2` and takes the loaf with `4C 52 B2`. The one gold counter
that sells the bread is Soru's Bakery in `koin4`, at 6000 a loaf. The
retail anchors carry the chests fed and a 99 999 999 purse; a run of its
own arrives with a few thousand.

The hand reads such **errands** off the disc: for every flag the next
anchor carries, the records of the stretch's waypoints and milestone scene
that set it, and of those, each one that takes an item from the bag. While
the bag is short of an errand's copies:

- **Its talks are played wherever they stand.** The chests stand in five
  rooms of `koin2`, each entered by its own `kor` door (P2[1..5]), so a chest
  outside the player's walk component is reached by a round trip through
  `kor` that lands on its side ([crossing scenes](pad-follower.md#crossing-scenes)). The
  first contact hands over the chest's own item and raises its
  `0x413..0x41A`; a talk that runs and raises nothing is not crossed to again
  until the bag holds more of the errand's item.
- **So are a waypoint's boss bands.** A live walk-on band in a waypoint
  whose record raises a flag the next anchor carries and stages a fight
  (itself or through a record it spawns), standing outside the player's
  walk component, is reached the same way, up to three round trips a visit.
  Any band is too many: crossing to every far band of `uru` replays its
  dream bands out of order and walls off the `urudre1` door. `chitei2`'s Jette fight (P2[13] at (18, 89), `0x4C4`) lies past
  the car from the side `deroa` P2[3] re-enters at (93, 108); the `0x4C8`
  its aftermath raises opens `map03`'s portal to `concend`.
- **It sells what the party has outgrown.** At any counter, an armament
  piece no present member is better off wearing - worth less, summed over
  its stat bonuses, than what each member who can wear it wears in its slot,
  and for a weapon no cheaper to swing ([`arts-command-gauge.md`](../../subsystems/arts-command-gauge.md))
  - is sold, the whole stack, before anything is bought. The slot is the
  record byte the piece's class names
  (`equip_session::record_byte_for_category`), and the hand walks each list
  by its own page: seven rows on the buy list, eleven on the sell list
  (`shop_cues::shop_list_page_rows`). Paged by sevens, a sale past the sell
  list's first page was struck off the visit, and the price the planner had
  already counted never reached the purse.
- **It keeps the heal reserve.** Three heals a member are bought before the
  errand's items, and a purchase that does not complete the errand leaves
  the reserve's price in the purse. Six of eight loaves bought out of 38225
  left a run with no heal for Gaza (`korb3` P2[2]).
- **It fights for the rest.** While the purse plus what the outgrown pieces
  sell for is short of the errands' price, it trains as it trains for
  levels, from a bed or, with no bed in reach and heals in the bag, from the
  bag; `kor` rolls the encounters the floors above it do not. The price it
  fights for includes refilling the bag to its fifteen heals a member, at
  the price of the heal that restores the most per gold: training from the
  bag spends the heals the next boss is fought with, and a run that stopped
  the moment the bread was paid for, then bought armour with the rest,
  met Gaza's second fight (`korb3`) with one Healing Flower.
- **It keeps the price back.** A counter sells it the errand's item first;
  heals and equipment come out of what is left over the price, and the
  item is never used as a heal (a Soru Bread restores HP). Equipment also
  leaves the heal refill's price in the purse, and once a counter has sold
  the errand its item the counters that sell heals are visited again with
  the change. Once only the refill is still owed, the fighting stops at the
  bag's three heals a member: training from the bag spends the heals it is
  fighting to buy back.

- **It goes back to a bed when the bag gives out.** Training out of the
  bag ends when the bag is down to its reserve, whatever the purse holds. At
  a waypoint that is not the item's own counter, a purse (with the outgrown
  armament sold) still short of the items and of the heal reserve a counter
  sells before them - three heals a member at the Healing Flower's price -
  sends the hand back to the scene whose rest last lifted the party, up to
  four doors away. It trains from that bed, and the outing goes on down the
  route past the scenes that roll nothing to the one the last outing fought
  in, and comes back the way it went. From a bed the fights cost the bag
  nothing, so it fights until the coin in hand pays for the items and the
  refill both. `kor5`'s keeper (P1[9]) is three doors above `kor`, the one
  floor of Sol's stairs that rolls: a run that came to `koin2` with 42 083
  gold and 7 480 of old gear went back up, fought four outings, and bought
  the eight loaves and nine heals at `koin4` out of 53 747. Without the
  walk back it bought seven loaves, the item counter having taken 3 600 for
  the reserve first, and met the dogs one chest short.

The waypoints put the stretch in order: `koin2` for the chests' first
contact (and the gold), `koin4` for the bread, `koin2` again to feed them.
`kor` P1[13]'s talk then raises `0x40A` and the doorway is clear.

## Arriving at a boss

Past Rogue's tower the anchors' party is level 30 and the run's is 48 to 53, so
a loss there is not a question of levels. What decides those fights is what the
party still holds when it reaches the door, and what a reload hands back:

- **It walks back to a rest before it leaves.** A hop out of a scene whose rest
  still works, with the lower of HP and MP under four fifths, walks to the rest
  first however far off it stands (no scene's clock running): the beats leave
  the party wherever the last talk stood, and `chitei2` has no rest past
  `deroa`'s keeper P1[7]. A lone member keeps to the rest's usual reach, since
  for it the walk is the danger: Vahn alone at level 2 crossing mist-era `dolk`
  for its bed wiped on most streams, on a stretch that walking straight out clears.
- **A fight on the lean does not end the talk.** An encounter rolled on the lean toward a keeper does not end the lean: the hand plays the fight and takes the lean up again. Ending it there would read the failure to face as a rest that lifts nobody ([below](#a-rest-that-stops-resting)) and strike `deroa` P1[7] off for the run. A keeper no
  walk reaches stays struck off: `bylon` P1[29] listed as a rest stops the
  bag standing in for one, and a run left `bylon` with Gala at level 8 of 20
  and 30000 gold poorer.
- **A party with no group heal fights for one where it is caught.** The Seru absorb is a per-kill roll on the monster record's catch rate (`FUN_801EC3E4`, `World::roll_seru_absorb`), so a run can kill `kor`'s and `koin2`'s monster 120 ten times and never learn Spoon. Dealt stream 7 then met Zora healing from a two-Berry bag and lost all twelve attempts. A party of two or more that knows no party-wide heal, standing in a scene whose encounter table holds a monster whose Seru teaches one, takes up to eight outings there (once a scene, `pad_hunt_group_heal`) before it plays the scene on.
  The hunt is the hand's own errand, as training is: it walks on its own frame budget, the stretch gets back the walking budget it had when the hunt began, and a walk that stalls ends the hunt rather than the stretch. A hunt that spent the stretch's budget once stalled the default stream at `rogue_tower -> jette_fortress`, its party low on MP, after it had learned the heal on its first outing.
- **A wipe ends the talk it happened on.** A fight that wiped the party on the walk to a talk used to send the next side's walk into the same game-over screen, which the fight loop reported as a fresh wipe ("wiped after 0 ticks", `taiku` P1[35]); the talk now returns the wipe, and a standing game over is not fought again.
- **Only a race walks for AP.** The walk for AP after a boss wipe
  (`pad_charge_for_race`) spent every heal in the dungeon, and the attempts it
  prepared left Zora higher than the attempt before it. Spirit turns earn the same
  in the boss's own rounds, so only Koru's race takes the walk: that race is lost
  on the rounds spent standing.
- **Every errand walks on its own budget.** The charge for a race, the heal hunt,
  training and the walk back to an errand's last bed (`pad_errand_from_rest`) each
  take a frame budget of their own (the charge's never shorter than what the
  stretch had left), and the stretch gets back what it had when the errand began.
  The race growing walks against a deadline a third short of the stretch's, and
  its fights draw on an allowance of their own. A walk that stalls or runs out of
  time ends the errand, not the stretch; only a wipe is the stretch's. A
  retail-correct engine change re-deals every later encounter, and on a shared
  budget one errand that ran long on the new deal spent the stretch.
- **A doomed save is not reloaded for ever.** A milestone's save counts as fit
  when nobody is under two fifths of its HP, the party holds a third of its MP or
  the bag's MP reserve, and the bag holds its heal reserve; a scene whose rest
  still works makes any party fit, since the save stands beside what mends it.
  The run keeps the last
  fit save within three milestones beside the latest one, as a player keeps an
  older slot. Once the latest save, unfit, has lost twice, the next reload is the
  fit one, and the stretches between are played again each as itself.
- **A lone trainee goes back to the bed early.** A member alone with a working
  rest ends an outing under four fifths of its HP, not 55%: nothing shares the
  hits, and a level-1 Noa who walked on at 90 of 150 from `cave01`'s Terra met
  three foes she could neither beat nor outrun.

## A rest that stops resting

A keeper's record carries the `4C 82` restore on one branch of its story,
and the hand finds rests by the op, not the branch. `cave01`'s Terra (P1[2])
restores on the `0x15C` stage; once `0x15D` / `0x15E` are up her talk sends
the party on toward Mt. Rikuroa and restores nothing, and the overworld
past the cave's mouth does not reach a town in that stretch. A rest the hand
takes under its line that lifts nobody is remembered as dry, keyed by the
state of the system flags its own record tests, so the hand stops walking
to it until one of those flags moves; a room marker or latch the record
never reads does not reset it.

Training from a home whose every rest is dry heals from the bag instead
(the field menu, to nine tenths) and goes on while the bag lasts. Before
this, Noa's training ended at the first outing that left her under three
fifths, and how far she got was the rand stream's: on eight dealt streams
from the run's own `snowdrift_cave` save she reached Caruban at level 5 or 6
on six and at 8 (the target) on two, and only those two cleared him. With
the bag standing in, all eight reach level 8, and seven clear him (six on
the first try); the eighth stalled before the fight on the mountain's
`P2[45]` / `P2[60]` terrace pair, which the planner reads as ledge hops
([how the pad tier walks](pad-tier.md)). Caruban (1024 HP, about 150 a round on one member) outlasts a
level-6 Noa and level-5 Vahn by one or two rounds; a level-8 Noa ends the
fight first.

Two fights stand in `rikuroa`, and only the second is Caruban. The party the
continuous run carries in is Noa alone (`cave01` P1[0] removes every member
and adds her, `3D 00 .. 3D 02`, `3C 01`), and she meets the 640-HP formation
row 16 alone, staged by the walk-on bands P2[46] / P2[47]. The cutscene band
P2[48] then hands the party back to Vahn (`3D 00 .. 3D 02`, `3C 00`), and
P1[3]'s talk adds Noa (`3C 01`) and stages Caruban, row 17, against both -
`rikuroa_post_caruban` holds Vahn and Noa at level 6. Noa has no Ra-Seru in
that stretch (her record's equipment slot 2 is empty), so her Hyper Arts -
Vulture Blade and Frost Breath as well as Hurricane Kick, the bank walk's
groups 1..3 - swing plain arrows, and the hand plans her normal arts only.
Two hand rules carry row 16 across streams. A scene whose staging band is
still ahead runs from its random fights even while another band's flag gates
that band (P2[47]'s C2 is P2[46]'s `0x283`): fought, they took Noa to 272 of
423 before row 16 on a stream whose bag held one heal. And a member who stands
alone trains to the target level itself rather than one under it
(`pad_training::under_levelled`), since every hit lands on her; level 8 won
row 16 only on streams whose drops had left heals in the bag. The level
target looks six milestones ahead (`LEVEL_LOOKAHEAD`): at five, the stretch
into `cave01` aimed Noa at the level-6 anchors while Terra's rest still
worked, and the next stretch's level-9 target came after it had gone dry. And a
shop buys a weapon for a member the coming stretches seat who has not
joined yet, into the bag ahead of the present members' armour: retail's Noa
fights row 16 with the Nail Glove `dolk` sells, and she joins in `cave01`
unarmed with no counter on her stretch. The same counters stock heals for
that member too (`joining_members`: a character the anchors ahead show grown
past level 1), for the stretches she shares with the party. Alone she sees only
her half of the bag ([`inventory.md`](../../subsystems/inventory.md#the-active-window)),
so none of those heals reach her `cave01` training, and past half her HP with
nothing to heal with she runs.

## A counter the story has closed

A merchant's talk can run and sell nothing. `dolk2`'s Arms Dealer (P1[11])
and Tool Dealer (P1[12]) each test `0x27D` ahead of their shop op and, while
it is up, call out their sale and loop back. The flag is the festival's:
the market's walk-on band P2[11] raises it (with its own latch `0x27C`) the
first time the party crosses `(69..71, 94)` after Caruban, which is on the
way to both counters. The keepers P1[13] and P1[46] test it too. Three records
lower it again: P2[14], the last stage of Noa's talk ladder (P1[2] raises
`0x2FE`, then `0x2FF`, then spawns it), and P2[16] / P2[15], which the gate
bands P2[0] / P2[1] spawn in place of their scene change while it is up.

So when a talk opens no shop screen, the hand reads the merchant's record
for a system flag it tests that is up and that some record of the scene
lowers, and plays what lowers it: first the NPC whose record, or a record
it spawns, does (one stage a contact, up to six), then a walk-on band whose
record does. It then goes back to the counters. A counter still closed
after that is remembered with the flags it was closed on, and the hand
looks in again before it leaves the scene once one of them has come down.

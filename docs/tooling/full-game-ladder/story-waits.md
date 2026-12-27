# Full-game ladder: errands, bosses and rests

Part of [the full-game ladder](../full-game-ladder.md): items that the party has to buy before the
story goes on, how the hand prepares for a boss, and what it does when an inn or a shop stops
working.

<a id="an-errand-the-story-waits-on"></a>

## Required errands

Some stretches need an item that the party has to buy. The hand finds such errands on the disc:
for every flag that the next anchor carries, it takes the records of the stretch's waypoints and
milestone scene that set the flag, and keeps those that take an item from the bag.

### The Sage's Gate

This is the main example. `kor`'s guard dogs (P1[9] / P1[10]) stand in the `korb2` doorway until
`0x40A`:

1. Each of `koin2`'s eight Sage's Treasure Chests (P1[8..15]) raises its flag (`0x40B..0x412`)
   only when it is handed a Soru Bread. It asks the bag with `4C DC B2` and takes the loaf with
   `4C 52 B2`.
2. The only gold counter that sells the bread is Soru's Bakery in `koin4`, at 6000 a loaf. The
   retail anchors have the chests fed and a purse of 99 999 999; a run of its own arrives with a
   few thousand.
3. Once all eight flags are up the Sage's Gate (`kor` P1[13]) spawns `kor` P2[10], which raises
   `0x40A`.

The waypoints put the stretch in this order: `koin2` for the chests' first contact (and the gold),
`koin4` for the bread, `koin2` again to feed them.

### Rules while an item is missing

- **The errand's talks are played wherever they are.** The chests are in five rooms of `koin2`,
  each entered by its own `kor` door (P2[1..5]), so a chest outside the player's walk component is
  reached by a round trip through `kor` that lands on its side ([crossing
  scenes](pad-follower.md#crossing-scenes)). The first contact hands over the chest's own item and
  raises its `0x413..0x41A`. A talk that runs and raises nothing is not crossed to again until the
  bag holds more of the errand's item.
- **Boss bands of a waypoint** are reached in the same way, up to three round trips a visit: a
  live walk-on band outside the player's walk component whose record raises a flag that the next
  anchor carries and stages a fight (itself or through a record that it spawns). Other far bands
  are left alone, because crossing to every one of `uru` would replay its dream bands out of order
  and wall off the `urudre1` door. `chitei2`'s Jette fight (P2[13] at (18, 89), `0x4C4`) is an
  example: it is past the car from the side that `deroa` P2[3] re-enters at (93, 108), and the
  `0x4C8` that its aftermath raises opens `map03`'s portal to `concend`.
- **Outgrown armament is sold**, the whole stack, at any counter and before anything is bought. A
  piece is outgrown when no present member is better off wearing it: it is worth less, summed over
  its stat bonuses, than what each member who can wear it wears in its slot, and, for a weapon, is
  no cheaper to swing ([`arts-command-gauge.md`](../../subsystems/arts-command-gauge.md)). The
  slot is the record byte that the piece's class names
  (`equip_session::record_byte_for_category`). The hand walks each list by its own page, seven
  rows on the buy list and eleven on the sell list (`shop_cues::shop_list_page_rows`), so that a
  sale past the sell list's first page is completed.
- **A heal reserve comes first.** Three heals a member are bought before the errand's items, and a
  purchase that does not complete the errand leaves the reserve's price in the purse. If the
  loaves came first they could leave no heal for Gaza (`korb3` P2[2]).
- **The errand's price is kept back.** A counter sells the hand the errand's item first. Heals and
  equipment come out of what is left, and the item is never used as a heal (a Soru Bread restores
  HP). Equipment also leaves the price of the heal refill in the purse, and once a counter has
  sold the errand its item, the counters that sell heals are visited again with the rest.

### Earning the gold

While the purse plus the price of the outgrown pieces is short of the errands' price, the party
fights for the rest, as it trains for levels. It trains from a bed or, with no bed in reach and
heals in the bag, from the bag. `kor` rolls encounters, and the floors above it do not.

- The price includes refilling the bag to its fifteen heals a member, at the price of the heal
  that restores the most per gold, because training from the bag spends the heals with which the
  next boss (Gaza's second fight, `korb3`) is fought.
- Once only the refill is still owed, the fighting stops at the bag's three heals a member, since
  going on would spend the heals that it is fighting to buy back.
- Training from the bag ends when the bag is down to its reserve, regardless of the gold in the purse. At a
  waypoint that is not the item's own counter, a purse (with the outgrown armament sold) still
  short of the items and of the heal reserve that a counter sells before them (three heals a
  member at the Healing Flower's price) sends the hand back to the scene whose rest last lifted
  the party, up to four doors away.
- From that bed the fights cost the bag nothing, so it trains until the coin in hand pays for the
  items and the refill both. The outing goes down the route past the scenes that roll nothing to
  the one in which the last outing fought, and comes back the same way. `kor5`'s keeper (P1[9]) is
  three doors above `kor`, the one floor of Sol's stairs that rolls.

## Arriving at a boss

Past Rogue's tower the anchors' party is level 30 and the run's is 48 to 53, so a loss there does
not come from low levels. Those fights depend on the HP, MP and items that the party still has at
the door, and on what a reload gives back.

### Before the fight

- **Walking back to a rest.** On a hop out of a scene whose rest still works, with the lower of HP
  and MP under four fifths, the hand walks to the rest first, however far it is (if no clock of
  the scene is running). The beats leave the party wherever the last talk was, and `chitei2` has
  no rest past `deroa`'s keeper P1[7]. A lone member keeps to the rest's usual reach, because for
  it the walk is the danger (Vahn alone at level 2 crossing mist-era `dolk` for its bed).
- **A fight on the way to a keeper.** If an encounter rolls on the lean toward a keeper, the hand
  plays the fight and takes the lean up again. Otherwise it would read the failure to face as a
  rest that lifts nobody ([below](#a-rest-that-stops-resting)) and strike `deroa` P1[7] off for
  the run. A keeper that no walk reaches stays struck off: if `bylon` P1[29] were listed as a
  rest, the bag could no longer stand in for one.
- **Learning a group heal.** The Seru absorb is a per-kill roll on the monster record's catch rate
  (`FUN_801EC3E4`, `World::roll_seru_absorb`), so a run can kill `kor`'s and `koin2`'s monster 120
  ten times and never learn Spoon. A party of two or more that knows no party-wide heal, in a
  scene whose encounter table holds a monster whose Seru teaches one, takes up to eight outings
  there (once a scene, `pad_hunt_group_heal`) before it plays the scene on.
- **A lone trainee goes back to the bed early.** A member alone with a working rest ends an outing
  under four fifths of its HP, not 55%, because nobody shares the hits.

### After a wipe

- **Walking for AP** after a boss wipe (`pad_charge_for_race`) is done only for Koru's race, which
  is lost on the rounds spent standing. In other fights it would spend heals that the fight needs,
  and Spirit turns earn the same in the boss's own rounds.
- **The talk ends.** A talk on which a wipe happened returns the wipe, so that the next side's
  walk does not meet the same game-over screen as a new wipe. A game over that is already up is
  not fought again.
- **Which save is reloaded.** A milestone's save counts as fit when nobody is under two fifths of
  its HP, the party holds a third of its MP or the bag's MP reserve, and the bag holds its heal
  reserve. A scene whose rest still works makes any party fit. The run keeps the last fit save
  within three milestones beside the latest one, as a player keeps an older slot. Once the latest
  save, unfit, has lost twice, the next reload is the fit one, and each stretch between is played
  again.

### Frame budgets

Errands do not use up the stretch's walking budget. The charge for a race, the heal hunt, training
and the walk back to an errand's last bed (`pad_errand_from_rest`) each have a frame budget of
their own (the charge's never shorter than what the stretch had left), and the stretch gets back
what it had when the errand began. The race's training walks against a deadline a third short of
the stretch's, and its fights draw on an allowance of their own. A walk that stalls or runs out of
time ends the errand and not the stretch. Only a wipe counts against the stretch, since a
retail-correct engine change alters every later encounter and can make any errand long.

<a id="a-rest-that-stops-resting"></a>

## Inns and beds that stop working

A keeper's record carries the `4C 82` restore on one branch of its story, and the hand finds rests
by the op and not by the branch. `cave01`'s Terra (P1[2]) restores on the `0x15C` stage. Once
`0x15D` / `0x15E` are up her talk sends the party on toward Mt. Rikuroa and restores nothing, and
the overworld past the cave's mouth does not reach a town in that stretch.

A rest that lifts nobody, taken while the party is under its line, is remembered as dry, keyed by
the state of the system flags that its own record tests. The hand stops walking to it until one of
those flags moves; a room marker or latch that the record never reads does not reset it.

Training from a home whose every rest is dry heals from the bag instead (the field menu, to nine
tenths) and goes on while the bag lasts.

### Training Noa for Mt. Rikuroa

`rikuroa` has two fights, and the target level comes from them:

| Fight | Party | Staged by |
|---|---|---|
| a 640-HP formation, row 16 | Noa alone (`cave01` P1[0] removes every member and adds her, `3D 00 .. 3D 02`, `3C 01`) | the walk-on bands P2[46] / P2[47] |
| Caruban, row 17 (1024 HP, about 150 a round on one member) | Vahn and Noa. The cutscene band P2[48] hands the party back to Vahn (`3D 00 .. 3D 02`, `3C 00`) and P1[3]'s talk adds Noa (`3C 01`) | P1[3]'s talk |

Caruban outlasts a level-6 Noa and a level-5 Vahn by one or two rounds, and a level-8 Noa ends the
fight first, so she trains to the target level 8. `rikuroa_post_caruban` holds Vahn and Noa at
level 6.

Noa has no Ra-Seru in that stretch (her record's equipment slot 2 is empty), so her Hyper Arts
(Vulture Blade and Frost Breath as well as Hurricane Kick, the bank walk's groups 1..3) swing
plain arrows, and the hand plans her normal arts only.

These rules get her past row 16 on every stream:

- A scene whose staging band is still ahead runs from its random fights, even while another band's
  flag gates that band (P2[47]'s C2 is P2[46]'s `0x283`).
- A member alone trains to the target level itself and not to one under it
  (`pad_training::under_levelled`), since every hit lands on her. The target looks six milestones
  ahead (`LEVEL_LOOKAHEAD`), so Noa trains to the level-9 target of the stretch after `cave01`
  while Terra's rest still works.
- A shop buys a weapon for a member who has not joined yet but is in the coming stretches, into
  the bag, ahead of the present members' armour. Retail's Noa fights row 16 with the Nail Glove
  that `dolk` sells, and she joins in `cave01` unarmed with no counter on her stretch.
- The same counters stock heals for that member (`joining_members`: a character that the anchors
  ahead show grown past level 1), for the stretches that she shares with the party. Alone she sees
  only her half of the bag ([`inventory.md`](../../subsystems/inventory.md#the-active-window)), so
  none of those heals reach her `cave01` training, and past half her HP with nothing to heal with
  she runs.

<a id="a-counter-the-story-has-closed"></a>

## Closed shops

A merchant's talk can run and sell nothing. `dolk2`'s Arms Dealer (P1[11]) and Tool Dealer
(P1[12]) each test `0x27D` ahead of their shop op and, while it is up, call out their sale and
loop back. The flag belongs to the festival: the market's walk-on band P2[11] raises it (with its
own latch `0x27C`) the first time that the party crosses `(69..71, 94)` after Caruban, which is on
the way to both counters. The keepers P1[13] and P1[46] test it too. Three records lower it again:
P2[14], the last stage of Noa's talk ladder (P1[2] raises `0x2FE`, then `0x2FF`, then spawns it),
and P2[16] / P2[15], which the gate bands P2[0] / P2[1] spawn in place of their scene change while
it is up.

When a talk opens no shop screen, the hand does the following:

1. It reads the merchant's record for a system flag that the record tests, that is up, and that
   some record of the scene lowers.
2. It plays what lowers the flag: first the NPC whose record, or a record it spawns, does (one
   stage a contact, up to six), then a walk-on band whose record does.
3. It goes back to the counters. A counter still closed is remembered with the flags on which it
   was closed, and the hand looks in again before it leaves the scene once one of them has come
   down.

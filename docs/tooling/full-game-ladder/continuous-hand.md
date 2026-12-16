# Full-game ladder: how the continuous hand plays

Part of [the full-game ladder](../full-game-ladder.md): the continuous hand's choices: chests, MP, aim, bag, running, options and clocks.

The continuous hand is the pad tier's hand plus what a player who means to finish the game does
between fights: shopping, equipment, rest and training. The segmented passes do none of this.

## The upkeep pass

On arrival in a field scene, before it heads for the next door, the hand does the following in
order.

### Shops

It walks to each placed NPC whose record (or a record it spawns) carries a priced stock list (op
`0x49` sub-0) and talks. The ladder takes the host's part for the screen: it opens the staged shop
in a menu runtime of its own (`MenuRuntime::open_field_overlay_requests`), steps it on pad edges
with the field frozen (`MenuRuntime::step_field_session`), and lets the merchant's record resume
once the screen has closed.

It buys in this order:

1. Three healing items for each present member.
2. The affordable piece of equipment that improves a present member's slot the most, through the
   recipient picker, which equips it at once.
3. Healing items up to fifteen for each present member.
4. If the purse pays for that stock twice over, up to four stocks, and MP restoratives beside
   them, each out of a part of the purse so that the next town's armour can still be bought
   (`ropeway` and `station3` are the last counters before Cort).

The rules behind it:

- **Stock is counted by HP**, in Healing Flowers (800 HP each). Counted by the item, 38 Healing
  Leaves read as a full stock, and a run with seven Flowers met Van Saryu (`jagaroom`) with none.
- **A heal is ranked by HP restored per gold.** A full restore (the Healing Berry) counts as a
  present member's maximum HP; `doman`'s counter, the last before Nivora's three solo duels, sells
  no other restorative. A stock is priced in the heal on the counter, because at 800 HP a coin
  `conc3`'s Healing Berries would cost 135000 gold a stock.
- **A counter that sells a healing item is visited first.** `retock`'s arms dealer (P1[34]) once
  took 46800 of 49991 gold before its item counter (P1[36]) was reached. At a counter without
  heals, a bag short of its three keeps 300 gold back.
- **It sells only when short of heals.** At a counter that sells one, a bag under its fifteen a
  member first sells, in whole stacks, the armament that no member who has joined is better off
  wearing. On the way into Nivora's duels it also sells the accessories it never wears (a Golden
  Book, a Zero Defense; guards are kept). A sale that the screen does not complete is dropped from
  that visit's list.
- **A merchant is visited again** only with a different purse or bag, or once a counter that the
  story had closed has opened ([closed shops](story-waits.md#a-counter-the-story-has-closed)). One
  that could not be walked to is tried again at the start of each round of beats: `doman`'s
  (P1[6]) is in Dr. Usha's laboratory, which the intercom's cutscene (P1[18]) carries the party
  into and a later walk-on of the same pass walks it back out of.

### Equipment

It opens Start, Equip, each member, the Best Equipment row. That row covers only the four armament
slots, so the hand then fills each member's empty Goods slots from the bag, best passive first
(HP, attack and arts boosts ahead of guards), never two of one passive on a member and never Rage,
Zero Defense, Last Attack or No Escape.

Best Equipment (`FUN_801CF760`) ranks a weapon by its stats alone, and a weapon outside the
wearer's class raises the arm command's AP cost
([`arts-command-gauge.md`](../../subsystems/arts-command-gauge.md)). The Astral Sword costs Vahn
54 a swing, so his nine-command art no longer fits a turn, and Koru (`nilboa` P2[20]) outlasts
him. After the row, the hand therefore reads each member's arm cost off its player battle file, as
the battle loader does (`swing_command_costs`), and puts on the cheapest weapon in the bag, with
the best attack among equals (Start, Equip, the member, the weapon row, the weapon, Yes).

### Rest

Under four fifths of its HP in a scene without encounters, it takes the scene's rest: a bed's
walk-on band, or a keeper whose record runs the `4C 82` restore. The keeper's picker is answered
with the option whose branch reaches the restore soonest. Where encounters roll, only a rest
within 32 tiles is used, and only by a party under half.

### The scene's story

It plays the beats pass ([the beats pass](seated-tier.md#the-beats-pass)) without waiting for a
door to refuse, for up to twelve rounds while a round still gains a flag. (A staged talk plays one
stage a contact: `cave01` P1[2], Terra, raises `0x158`..`0x15E` one talk at a time.)

Outside the milestone's own scene the pass walks only the bands that carry the story: a record
that raises a still-clear flag which the anchors ahead carry and nothing in the scene lowers
again. Room markers are raised on the way in and cleared on the way out, and crossing a dungeon
for one costs fights and gains nothing. For the same reason, rounds past the segmented pass's
three continue only while one raises a flag that the pass has not seen up before (`bylon`'s
`0x528` / `0x529` toggle with every walk across the scene).

When a hop out of such a scene fails, the scene gets the full pass. `retona`'s wall switches P2[4]
/ P2[5] raise only room markers and are the way down from the summit, `doman`'s P2[1] walk carries
the party to the side of the `map03` door, and `taiku`'s way back to `map03` raises no anchor flag
either.

### Training

While a present member is more than a level short of the [target](#level-target), and the scene
has a rest, it trains from that bed. It goes out to where the encounters roll (the scene itself
when its rest is close by, else the next scene of the route), takes the fights it expects to win
until a member is under 55%, and returns to the bed, without using the bag. When the levels are
reached it shops and rests once more and moves on. A walk that stalls ends the training and not
the stretch, and an outing that does not arrive sends the next one somewhere else. If a bed stops
working, the bag takes its place ([inns and beds that stop
working](story-waits.md#a-rest-that-stops-resting)), because the levels are worth more against the
next boss than the restoratives.

### Exceptions

At a waypoint the hand plays the waypoint's story without this pass, except that a party with
under half its stock of heals (fewer than seven a member) stocks up and rests first. `retock`'s
beats lead straight into the `jagaroom` fight (13245 HP), and `son`, the dock on the way to
`taiku`, is the last counter before Zora (F9, 22422 HP, a party-wide breath every other round).

A talk or a stay that carries the party out of the scene (`dolk2`'s inn plays Noa's dream and
brings it back) leaves the rest of the pass for the return. A stay taken during training brings
the party back to the training alone.

## Level target

The target is each character's level in the anchor six milestones ahead (`LEVEL_LOOKAHEAD`), read
only as far as every later anchor agrees with it (several chapter-1 anchors are other sessions),
and without the anchors outside the order check. It looks six ahead because a party trains where
the rests are, not inside the dungeon where an anchor was saved. Near the end of the spine the
sixth milestone ahead has no party (the ending's anchors are the debug credits), so the target is
the furthest anchor within six that does: Biron's castle, levels 50..53, for the stretches from
Jette's fortress on.

A scene whose beats include a staged fight trains before them, and so does a scene with a bed
while a member is five or more levels below the target. `conc3` is the last bed before Rogue's
tower, Jette's fortress and Cort (`chitei2`, 50000 HP), and its boss band is already down when the
run arrives, so the party trains there for Cort.

This makes `conkram_past -> rogue_tower` by far the longest stretch of a part C run. The party
reaches `conc3` about fifteen levels under 50..53 and trains the difference there, millions of
frames of fights, where part B seeds the anchor's party and crosses the stretch in a few seconds.
Every outing aims at `conc2`'s fields through the north gate (28, 15), which `conc3` `P2[13]`
holds shut: on each of its branches (`0x3E1` / `0x3E5` pick which) a guard or a growl turns the
player back. Each outing stalls there (`a script on the walk carried it to the same spot`), and
the fights are `conc3`'s own on the way to the gate.

<a id="it-opens-the-chests-the-retail-run-opened"></a>

## Chests and beats ahead

A placed chest (a partition-0 record that gives an item) is a beat wherever the run stands if an
order-checked anchor up to five milestones ahead carries its flag. This is for the Point Card:
`town0c` / `town0d` P0[17] (`0x10F`) is in Rim Elm, and the playthrough first holds the card at
Mt. Rikuroa, after every visit that the next anchor's flags would allow there. With it, every
purchase credits the card's points (`World::credit_point_card`, `FUN_801DB7F4`'s accrual arm) and
the shop waits on the card's message (window 31) until a confirm, which the hand presses. The
run's `[point card]` line prints whether the card is held, the bank, and the messages confirmed.

Other beats still follow the next anchor's flags, with one exception. Standing early in the scene
of the milestone after next, the hand plays toward that milestone's anchor as well: Noa's stretch
begins in `cave01` during the stretch that ends at `ravine`, whose anchor is another session's and
carries none of the cave's flags.

## Which random encounters it fights

At each round prompt the hand estimates what the fight will cost: what the foes still hold, times
what the run's fights have cost so far in party HP per foe HP, times `(n + 1) / 2` for a group of
`n`. It fights while that is under three fifths of what the party has left, and otherwise runs.
The exchange rate is learned across the whole run, so the hand takes larger groups as the party
grows stronger. With any member under a quarter of its HP it runs, because the next round that
hits that member drops it, and a revive in battle leaves it at 1 HP.

<a id="its-mp-is-for-the-fights-it-cannot-run-from"></a>

## Use of MP

In a random encounter a
member casts only a spell that leaves it half its MP; a fight that forbids
running is cast at freely.

<a id="it-aims"></a>

## Choice of target

A strike, an Arts string or a damage cast at one foe goes to a foe that the hand picks and not to
the one where the target cursor opens (the member's last target while it stands). A cast goes to
the standing foe that the element matrix makes it hardest on
(`matrix[summon creature element][foe element]`, `FUN_801DD864`); a strike, or a tie, goes to the
one with the least HP left. The spell itself is chosen against the same foe.

It moves the cursor with Right, which runs retail's angular target ring (`FUN_801D8A88` builds it
from the seats, `FUN_801D8D00` steps it), and confirms where the cursor stands after a dozen
presses. The ring covers four seats, so no cursor reaches a fifth foe (a Divide clone) while the
four below it stand
([`battle-command-flow.md`](../../subsystems/battle-command-flow.md#the-cursors-opening-and-the-fifth-seat)).
The segmented hands confirm the opening slot.

The run's `[aim]` line counts the frames spent stepping and the commits that landed off the
opening foe. It also checks the engine: a strike confirmed on a foe must dispatch
(`World::dispatch_pending_party_action`) against that foe while it stands, since the cursor, the
commit and the actor's target byte `+0x1DD` should hold one value. A strike that went elsewhere
prints its member, the foe confirmed and the actor struck. Strikes redirected because the foe fell
first (`FUN_801DB124`) or because the member was confused (`FUN_801E7320`) are not counted.

<a id="its-bag-is-for-the-fights"></a>

## Use of items

- **When.** On the road a party of two or more uses a restorative only under 45%, and a lone
  member under 65%. It does not open the menu on an empty bag.
- **Spells first.** It heals with Start, Magic, the caster, the spell, and the weakest member or
  the group confirm, through the engine's own field cast (`apply_spell_outcome`), picking the cast
  that restores the most across the party. A caster spends only the MP above three fifths of its
  pool, the level to which the bag tops MP up before a staged fight, and all of it once the bag
  holds no restorative. On the way to a boss with an empty bag the MP is kept for the boss, unless
  a member is under a quarter of its HP (the Delilas duels leave `nivora_late` a party with Noa at
  1 HP and no bed in `nilboa`).
- **Rest** is taken for low MP as well as low HP, whichever is lower.
- **Before a staged fight** it equips what the last chest held, takes a rest that is close by, and
  opens the bag only under three fifths, for HP, and for MP when the lowest member is under three
  fifths.

<a id="on-the-way-to-a-boss-it-runs"></a>

## Encounters on the way to a boss

In a scene whose story waits behind a staged fight on a walk-on band, the beats pass flees every
random encounter, except on training outings, to keep the party's HP and bag for the boss. Dohati
(`dohaty` P2[10], 17200 HP, a party-wide breath every third round), for example, is at the end of
a castle full of encounters.

<a id="its-options-travel-with-its-saves"></a>

## Options

The options screen's settings are part of the save, as on a retail card (SC `+0x58C`;
[`save-screen.md`](../../subsystems/save-screen.md#what-a-card-load-restores)). A wipe's reload, a
checkpoint kept under `LEGAIA_FGL_CHECKPOINT_DIR` and a seed from an anchor therefore all use the
Field Move setting that their save was written with. Walking instead of running misses `jouind`'s
timed switch pair on every try.

<a id="it-runs-when-walking-is-what-holds-it"></a>

## Walking and running

A New Game walks, and the playthrough's player had switched Field Move to Run by Mt. Rikuroa
(every order-checked anchor from `mt_rikuroa` on holds `1` at SC `+0x58C`). The continuous player
keeps walking until it stalls, without a wipe, in a stretch whose anchor runs. It then sets Run in
the pause menu, once, and continues in the same session on what is left of its budget, and sets it
again on any reload of an earlier save. The switch waits for a stall because a runner meets
corners and stones differently from a walker (`ropeway` at (24, 27), Sol's lower floors before
Gaza's second fight). It first happens at `jouind`'s switch pair.

<a id="it-waits-on-a-running-clock"></a>

## Countdowns

When a hop fails while the field's op `4C D3` countdown is armed (`FUN_801D2EBC`, read from the
engine) and its expiry flag is clear, the story is waiting for the clock. The hand stands still
until it runs out and then looks at the scene again. `chitei2`'s collapse works this way: its
expiry flag `0x4C7` is what the entry script's `0x4C8` hand-off tests, and no record on the disc
sets it.

Some countdowns end in a game over. `taiku`'s escape clock (`0x396`, armed by P2[16] after Zora)
makes the entry script spawn P2[20], which raises `0x501` and `0x616` and changes scene to
`map03`, whose cruise P2[9] then ends on `4C EA`, the scripted game over, because `0x616` is set.
The hand plays such an arrival through before routing from it, and a game over reloads the
stretch's save as a wipe does.

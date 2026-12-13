# Full-game ladder: how the continuous hand plays

Part of [the full-game ladder](../full-game-ladder.md): the continuous hand's choices: chests, MP, aim, bag, running, options and clocks.

The continuous hand is the pad tier's hand plus what a player who means to
finish the game does between fights. Everything below is off in the
segmented passes, which play exactly as the sections further down describe.

**On arrival in a field scene**, before it heads for the next door, it runs
one upkeep pass, in this order:

1. **Shops.** It walks to each placed NPC whose record (or a record it
   spawns) carries a priced stock list (op `0x49` sub-0) and talks. The
   ladder plays the host's part for the screen: it opens the staged shop in
   a menu runtime of its own (`MenuRuntime::open_field_overlay_requests`),
   steps it on pad edges with the field frozen
   (`MenuRuntime::step_field_session`), and lets the merchant's record
   resume once the screen has closed. It buys three healing items for each
   present member first, then the affordable piece of equipment that
   improves a present member's slot the most (through the recipient
   picker, which equips it on the spot), then healing items up to fifteen
   for each present member. The stock is counted in Healing Flowers' worth
   (800 HP each), not in items: counted by the item, 38 Healing Leaves read
   as a full stock, and a run that bought seven Flowers at `rayman2` met Van
   Saryu (`jagaroom`) with none. A counter whose stock list sells a healing
   item is visited ahead of the others: `retock`'s arms dealer (P1[34])
   took 46800 of 49991 gold before its item counter (P1[36]) was reached,
   and the party met Dohati with one Healing Flower. At a counter that
   sells no healing item, a bag short of its three keeps 300 gold back for
   the counter that does. A merchant is visited again only with a
   different purse or bag, or once a counter the story had closed has
   opened ([a counter the story has closed](story-waits.md#a-counter-the-story-has-closed)). A counter the visit could not walk to is asked again at the start of
   each round of the scene's beats: `doman`'s (P1[6]) stands in Dr.
   Usha's laboratory, a walk component the street does not join, which
   the intercom's cutscene (P1[18]) carries the party into and a later
   walk-on of the same pass walks it back out of. Visited only on arrival,
   the counter was reached only when a stalled walk's action tap beside
   it happened to face it, and otherwise the duels were fought out of
   what the bag already held.
   A heal is ranked by HP restored per gold, and a full restore (the
   Healing Berry, "Restores maximum HP") counts as a present member's
   maximum HP: `doman`'s counter, the last before Nivora's three solo
   duels, sells no other restorative. At a counter that sells a heal, a bag
   under its fifteen a member first sells the armament no member who has
   joined (present or not) is better off wearing, whole stacks, as the
   errand rule below does for gold. On the way into Nivora's duels, which
   are fought out of `doman`'s heals alone, it also sells the accessories it
   never wears (a Golden Book, a Zero Defense; guards are kept): a run that
   came to the counter with 18329 gold bought six Healing Berries, and with
   the Golden Book sold fourteen. A sale the screen does not complete is
   struck off that visit's list rather than ending the visit: ending it
   there left `rayman2`'s item counter with a purse of 20000 and two
   Healing Flowers bought.
   A purse that pays for that stock twice over buys up to four stocks, and
   MP restoratives beside them, each out of a part of the purse so the next
   town's armour keeps the rest: past Jette's fortress the run carried 650000
   gold through `ropeway` and `station3` with its stock full, met no counter
   after them, and fought Cort out of an empty bag with Vahn at 22 MP. What a
   stock costs is counted in the heal on the counter, not at 800 HP a coin:
   read that way `conc3`'s Healing Berries priced a stock at 135000 gold, and
   a run left the counter holding 361508 and met Jette on 15% of its HP with
   no MP.
2. **Equipment.** Start, Equip, each member, the Best Equipment row. That row ranks only the four armament slots, so the hand then fills each member's empty Goods slots from the bag, best passive first (HP, attack and arts boosts ahead of guards), never two of one passive on a member and never Rage, Zero Defense, Last Attack or No Escape.

   Best Equipment (`FUN_801CF760`) ranks a weapon by its stats alone, and a weapon outside the wearer's class raises the arm command's AP cost ([`arts-command-gauge.md`](../../subsystems/arts-command-gauge.md)): the Astral Sword costs Vahn 54 a swing, his nine-command art no longer fits a turn, and Koru (`nilboa` P2[20]) outlasts him. So after the row the hand reads each member's arm cost off its player battle file, the way the battle loader does (`swing_command_costs`), and where a weapon in the bag swings cheaper than the one worn it puts that one on (Start, Equip, the member, the weapon row, the weapon, Yes), the best attack among equally cheap ones.
3. **Rest.** Under four fifths of its HP in a scene that rolls no
   encounters, it takes the scene's rest: a bed's walk-on band, or a
   keeper whose record runs the `4C 82` restore. A keeper's offer is a
   picker, answered with the option whose branch reaches the restore
   soonest. Where encounters roll, only a rest within 32 tiles is worth the
   walk, and only to a party under half.
4. **The scene's story.** It plays the beats pass
   ([the beats pass](seated-tier.md#the-beats-pass)) without waiting for a door to refuse, for up
   to twelve rounds while a round still gains a flag (a staged talk plays
   one stage a contact: `cave01` P1[2], Terra, raises `0x158`..`0x15E` one
   talk at a time). Outside the milestone's own scene this pass walks only
   the bands that carry the story - a record that raises a still-clear flag
   the anchors ahead carry and that nothing in the scene lowers again. A
   room marker is raised on the way in and cleared on the way out, and
   crossing a dungeon for one costs fights and buys nothing.
   The extra rounds past the segmented pass's three go on only while a
   round raises a flag the pass has not seen up before: a room marker
   toggles with every walk across the scene (`bylon`'s `0x528` / `0x529`),
   and a round that only moved those gained nothing.
   When a hop out of a scene skimmed this way fails, the scene is owed the
   segmented pass's full one: `retona`'s wall switches P2[4] / P2[5] raise
   only room markers and are the way down from the summit, and `doman`'s
   P2[1] walk is what carries the party to the side of the `map03` door,
   and `taiku`'s way back to `map03` raises no anchor flag either.
5. **Training.** While a present member is more than a level short of the
   target, and the scene has a rest, it trains from that bed: out to where
   the encounters roll (the scene itself when its rest is close by, else
   the next scene of the route), walking legs and taking the fights it
   prices as winnable until a member is under 55%, then back to the bed. It
   spends nothing from the bag on those legs. When the levels are there it
   shops and rests once more and moves on. A walk that stalls ends the
   training, not the stretch, and an outing leg that does not arrive sends
   the next one somewhere else.
   A bed that stops working leaves the bag in its place
   ([a rest that stops resting](story-waits.md#a-rest-that-stops-resting)): a party short of the levels the
   next boss is beaten with does better with them than with the
   restoratives it would otherwise carry in.

**At a waypoint** the hand plays the waypoint's story, not this upkeep -
except that a party walking in with under half its stock of heals (fewer
than seven a member) stocks up and rests first. `retock`'s beats lead
straight into the `jagaroom` fight (13245 HP); a party that arrived there
with no heal, next to no MP and 36000 gold lost it six times. `son` is the
dock the boat lands at on the way to `taiku`, the last counter before Zora
(F9, 22422 HP, a party-wide breath every other round): a party that passed
it with eight Healing Flowers and 52000 gold fought Zora out of an empty bag
and lost three times in four.

A talk or a stay that carries the party out of the scene (`dolk2`'s inn
plays Noa's dream and brings it back) leaves the rest of the pass for the
return: the scene's story and its training still follow. A stay taken
during the training itself (a keeper whose rest plays the same dream)
brings the party back to the training alone, without the arrival pass
again; a party whose training ended at that dream walked on to Voz levels
short and wiped on the Genesis Tree's fight.

The **level target** is the anchors' own curve: each character's level in
the anchor six milestones ahead (`LEVEL_LOOKAHEAD`), read only as far as every later anchor
agrees with it (several chapter-1 anchors are other sessions), and leaving
out the anchors outside the order check. Six ahead, because a party is
trained where the rests are, not inside the dungeon an anchor was saved in.
Near the end of the spine the sixth milestone ahead carries no party (the
ending's anchors are the debug credits), so the target is the furthest
anchor within six that does: Biron's castle, levels 50..53, for the
stretches from Jette's fortress on. Without it those stretches trained to
nothing and the run met Songi in `noaru` at level 40.

A scene whose beats include a staged fight trains before them, since the
beats walk into the boss, and so does a scene with a bed while a member is
five or more levels below the target. `conc3` is the last bed before
Rogue's tower, Jette's fortress and Cort (`chitei2`, 50000 HP), and its
boss band is already down when the run arrives: a party that left it at
level 35 lost to Cort six times, one trained there to 41 beat him first
time.

That makes `conkram_past -> rogue_tower` the longest stretch of a part C
run by far, and the reason is the target, not the engine. The party reaches
`conc3` about fifteen levels under Biron's castle's 50..53 and trains the
difference there, millions of frames of fights, where part B seeds the
anchor's party and crosses the same stretch in a few seconds. Every outing leg aims at `conc2`'s fields through
the north gate (28, 15), which `conc3` `P2[13]` holds shut: on each of its
arms (`0x3E1` / `0x3E5` pick which) a guard or a growl turns the player back, so each
leg stalls there (`a script on the walk carried it to the same spot`) and the
fights are `conc3`'s own rolls on the way to the gate.

## It opens the chests the retail run opened

A placed chest (a
partition-0 record that gives an item) whose flag an order-checked anchor
up to five milestones ahead carries is a beat wherever the run stands,
not only when the next anchor carries it. The Point Card is the case:
`town0c` / `town0d` P0[17] (`0x10F`) lies in Rim Elm, and the playthrough
first holds it at Mt. Rikuroa, past every visit the next-anchor rule makes
there. Holding it, every buy credits the card's points
(`World::credit_point_card`, `FUN_801DB7F4`'s accrual arm) and parks the
shop on the card's toast (window 31) until a confirm, which the hand
presses. The run's `[point card]` line prints whether the card is held,
the bank and the toast edges pressed.

**Which beats it plays** is still the next anchor's flags. One exception:
standing early in the scene of the milestone after next, it plays toward
that milestone's anchor as well. Noa's stretch begins in `cave01` during the
stretch that ends at `ravine`, whose anchor is another session's and
carries none of the cave's flags.

**In a fight** it takes the random encounters it expects to win. At each
round prompt it prices the fight - what the foes still hold, times what the
run's fights have cost so far in party HP per foe HP, times `(n + 1) / 2`
for a group of `n` - and fights while that is under three fifths of what
the party has left. The exchange rate is learned across the whole run, so
the hand takes on larger groups as the party levels and gears up, and a
fight that turns goes back to Run on the next prompt. A member under a
quarter of its HP makes every encounter a run, whatever the sum says: the
first round that finds it drops it, and a fight's revive sets the fallen at
1 HP. Priced on the sum alone, `concnow` after Zora's fight was taken on
1 + 1 + 1708 HP, and the next surprise round wiped the party.

## Its MP is for the fights it cannot run from

In a random encounter a
member casts only a spell that leaves it half its MP; a fight that forbids
running is cast at freely.

## It aims

A strike, an Arts string or a damage cast at one foe goes to
the foe the hand picks, not the one the target cursor opens on (the
member's last target while it stands): a cast to
the standing foe the element matrix lands it hardest on
(`matrix[summon creature element][foe element]`, `FUN_801DD864`), a strike
and a tie to the standing foe with the least HP left. It steps the cursor
there with Right, which runs retail's angular attack-target ring
(`FUN_801D8A88` builds it from the seats, `FUN_801D8D00` steps it), and
confirms where the cursor stands after a dozen presses that have not
brought it there: the ring covers four seats, and a fifth foe (a Divide
clone) is one no cursor reaches while the four below it stand
([`battle-command-flow.md`](../../subsystems/battle-command-flow.md#the-cursors-opening-and-the-fifth-seat)). The spell it casts is chosen against the same best foe. The
segmented hands confirm the opening slot, so in them the ring is never
stepped. The run's `[aim]` line counts the frames spent asking for a step
and the commits that landed off the opening foe, and checks the engine
underneath: a strike confirmed on a foe must dispatch
(`World::dispatch_pending_party_action`) against that foe while it stands -
the cursor, the commit and the actor's target byte `+0x1DD` are three writes
of one value. Each strike that dispatched elsewhere prints its member, the
foe confirmed and the actor struck; a foe that fell first is the dead-target
redirect's (`FUN_801DB124`), and a confused member's strike is retargeted at the dispatch (`FUN_801E7320`); neither is counted.

## Its bag is for the fights

On the road a party of two or more spends a
restorative only under 45%, a lone member under 65%; it does not open the
menu on an empty bag. It heals with spells first: Start, Magic, the caster,
the spell, the weakest member or the group confirm, through the engine's own
field cast (`apply_spell_outcome`, the discounted MP debit and the heal),
picking the cast that restores the most across the party's deficits. A
caster spends only the MP above three fifths of its pool there - the line
the bag tops MP up to before a staged fight, so a cast on the road is never
paid for with a Magic Fruit at the boss's door - and all of it once the bag
holds no restorative: the run met Koru (`nilboa`) with an empty bag, two
members near death and every Spoon unspent. On the way to a boss an empty
bag's MP is the boss's, except when a member is under a quarter of its HP:
the Delilas duels hand `nivora_late` a party with Noa at 1 HP and no bed in
`nilboa`, and a hand that kept the MP lost Koru's race five times running
with her down from the first round. A rest is taken for low MP as
well as low HP (the lower of the two gauges reads against the line): a run
that reached Nivora's duels with Gala at 54 of 346 MP lost Che's on every
stream. Before a staged fight it wears what the last chest
held, takes a rest that is close by, and opens the bag only under three
fifths - for HP, and for MP when the member lowest on it is under three
fifths, since the casts are half of what a boss is beaten with.

## On the way to a boss it runs

In a scene whose story waits behind a
staged fight on a walk-on band, the beats pass takes no random encounter
(training outings excepted): the party's HP and bag are the boss's.
Dohati (`dohaty` P2[10], 17200 HP, a party-wide breath every third round)
is met at the end of a castle the hand had been fighting its way through:
it arrived at a third of its HP with the Healing Flowers spent on the
road, and lost six times.

## Its options travel with its saves

The options screen's words, Field
Move among them, are part of the save as on a retail card (SC `+0x58C`;
[`save-screen.md`](../../subsystems/save-screen.md#what-a-card-load-restores)),
so a wipe's reload, a checkpoint kept under `LEGAIA_FGL_CHECKPOINT_DIR` and
a seed from an anchor all play the Field Move their save was written with.
Walking instead of running misses `jouind`'s timed switch pair on every try.

## It runs when walking is what holds it

A New Game walks, and the
playthrough's player switched Field Move to Run by Mt. Rikuroa (every
order-checked anchor from `mt_rikuroa` on holds `1` at SC `+0x58C`). The
continuous player keeps walking until a stretch stalls short of a wipe in
a stretch whose anchor runs; then it sets Run where it stands, once, and
plays the stretch on in the same session and on what is left of its budget -
the option is a pause-menu toggle, and the reload it once took cost the Cort
stretch a second attempt on every dealt stream. It sets Run again on any
reload of a save from before the switch. Running from Mt. Rikuroa on re-dealt the whole
middle of the game, and a runner meets corners and stones differently: it
wedged in `ropeway` at (24, 27), and Sol's lower floors closed off Gaza's
second fight (`korb3` P2[2]). Held back, it first switches on at
`jouind`'s switch pair.

## It waits on a running clock

A hop that fails while the field's op
`4C D3` countdown is armed (`FUN_801D2EBC`, read from the engine), with its
expiry flag still clear, is the story waiting on the clock: the hand stands
still until the countdown runs out, then looks at the scene again.
`chitei2`'s collapse is the case: its expiry flag `0x4C7` is what the entry
script's `0x4C8` hand-off tests, and no record on the disc sets it.
Not every expiry is story: `taiku`'s escape clock (`0x396`, armed by P2[16]
after Zora) makes the entry script spawn P2[20], which raises `0x501` and
`0x616` and changes scene to `map03`; `map03`'s cruise P2[9] then ends on
`4C EA`, the scripted game over, because `0x616` is set. The hand plays such
an arrival through before routing from it, and a game over reloads the
stretch's save as a wipe does.

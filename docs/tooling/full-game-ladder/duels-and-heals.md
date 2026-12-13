# Full-game ladder: duels and heals

Part of [the full-game ladder](../full-game-ladder.md): the Delilas duels and how the fighter sizes and spends heals.

The three Delilas duels (`nilboa`: Che against Gala, Lu against Noa, Gi against Vahn) are one member alone against a foe of
about six times its HP, fought out of one bag. The fight is retail's. Each sibling casts its special on every third round
(`FUN_801E9FD4`, `0x801EB7C0..0x801EB81C`), its swings take retail's rolls, and the pick, the block, the hit, the special,
the turn order, the items and the Spirit account all run beside the retail bytes in
[the kernel differential](../retail-kernel-differential.md). What follows from the rolls is what the hand plays on
([`fight_duel.rs`](../../../crates/engine-shell/tests/full_game_ladder/fight_duel.rs), `duel_choice`):

- **The special is met in the stance.** Unguarded, Megaton Press takes a full Gala's whole bar; guarded, about 380.
- **Defence buys nothing.** The siblings' swings sit under the member's defence, where the
  [underdog rewrite](../../subsystems/battle-formulas.md#underdog-rewrite-chip-floor-and-cap) sizes a hit off the swing's own
  roll. Two more Shield Elixirs on Gala left Che's rounds at 112..428, as they were, and cost two turns. Attack is the ramp
  worth a turn. More than one Speed ramp made the duels longer and no safer.
- **An open turn needs HP for what comes before the next heal.** A heal can land behind the foe's own swing. So ahead of the
  special the member keeps this round's worst, the guarded special and a mean round; behind it, two of the worst, with a
  tenth of its bar over in both. The figures are the battle's own, over a prior until it has shown four open rounds.
- **A heal has to gain on the round it costs**, by an eighth of the bar. Spoon goes ahead of the bag. A bag down to Healing
  Leaves (200) is no heal: Vahn ate them at 160 a round until Gi's specials finished him, with 306 MP unspent.
- **Spells count.** A sibling can block a whole string on its first beat and never a spell, and each duellist walks in with
  150..350 MP. The turn goes on whichever is worth most: a Miracle, the entry, a spell, or the Point Card. A spell is priced
  through the port's own kernels, as in a race (Zenoir read 1003 on Che and took 973..1044), an entry by the mean of what it
  has taken, blocked strings included. A typist keeps its Spirit for the Miracle (about 1700 for 99 AP) and swings nine Low
  for nothing (about 800) between them.
- **The Point Card waits its turn.** Struck with on sight, ahead of the stance, the heals and the drinks, its 1200 off Lu
  pushed the Fury Boost and the Wonder Elixir back a cycle. The hand then read three rounds without a dent as a stalled duel
  and stopped healing: Noa fell in the seventh round on three attempts running.

Under `LEGAIA_FGL_TRACE` each turn prints a `[duel]` line with the choice, the costs it stood on and what each kind of turn
has taken. Any other solo duel alternates a Spirit round with an Arts round, and holds the stance below five eighths of the
member's HP or within three twentieths again of the foe's worst round.

A duel's heal is sized by the round it has to outlast, in any solo duel: it must leave the member clear of the line after
another round the size of the foe's worst so far, and when no item does that it is the largest in the bag. A Healing Leaf's
200 a round into 300..700 keeps a lone member alive and never attacking.

The rest is the same for every duellist:

- **Every heal is a single heal.** For a lone member a party heal (a
  Healing Fruit, all-party) restores the same as a single one, and it is on
  the heal arm's list.
- **The first duellist wears the bag's best Goods.** The upkeep only fills
  an empty Goods slot, so a run keeps on whatever its first chests held: the
  continuous run met Che with Gala in a Rot Guard and AP Boost 1 while the
  bag held a Power Ring, a War Soul and a Life Ring. Before the walk onto
  the duel band (and before any staged fight of the stretch to
  `nivora_late`), Gala trades his least wanted worn accessory for the bag's
  most wanted one he does not already wear, while the bag holds one worth
  more (the upkeep's own ranking of passives), and fights Che with ATK
  +20%, Arts Power and Max HP +10% (1891 to 2080). Only Gala: Che's duel is
  the one the bag runs out on, and Noa's and Vahn's are won out of an empty
  bag. An element guard stays on, since the damage finisher halves a monster
  special of the guarded element
  ([`battle-formulas.md`](../../subsystems/battle-formulas.md#finisher---fun_801ddb30)):
  a dress that took Noa's Wind Guard and Vahn's Fire Guard off lost Lu's
  duel six times on one stream. What came off goes back on before the first
  staged fight past the duels: Koru and the road to Zora are met in the
  Goods the run chose for itself; a party that kept the dress lost Cort
  (`chitei2`) six times on two streams.
- **Elixirs first, one turn each.** Before its first Arts round the member
  drinks the one-battle Elixirs whose ramp it lacks - attack and speed, and
  defence outside the Delilas duels - taking first the one that covers the most of them: a Wonder Elixir (all
  four stats) is the three single-stat ramps for one turn of the foe's
  swings instead of three. Each ramp is drunk once, though a repeat
  compounds as in retail ([`item-effect-table.md`](../../formats/item-effect-table.md#stat-up--buff-items-class-567)):
  a turn spent on a second ramp is a turn of the foe's swings with no Arts
  in it. A member whose Miracle string the
  boosted pool pays for drinks a Fury Boost first, and the Elixirs after
  it: with the boost taken, the arm once handed the member none, and Vahn
  fought Lu Delilas out of a bag of five Shield, five Power and two Wonder
  Elixirs and lost with Lu at about 2000. Resumed from that stream's own
  `nivora` save on four dealt streams, the duels' stretch took 0/0/0/0
  reloads where it took 8/1/1/1. Outside a duel the
  Fury Boost and the attack Elixir wait for a foe of ten times the party's
  largest HP, or for a race against a timed finisher (Koru) whatever that
  HP is: Koru's 20000 is ten times a 1891-HP Gala but not a 2080-HP one in
  a Life Ring, and a party that measured the race by HP alone typed short
  strings into it and lost six times.
- **The duellist walks in full.** At the door of a staged fight on the
  stretch to `nivora_late` the hand tops a party under nineteen twentieths
  up to full from the bag, whatever reserve the walk was holding for the
  boss: Che's duel is about thirty rounds out of one member's HP, and a Gala
  met at 1305 of 1818 (the road had spent his HP, and the bag sat at its
  boss reserve) fell with 470 of Che's 12000 left.
- **A kill waits a round it might come second in.** The finishing blow goes ahead of every heal and drink, but not into a
  special, and not with the member at the foe's worst round or under: the foe can act first, and a duellist has nobody
  behind it. A string that deals nothing there is the sibling's block, retail's rule
  ([block roll](../../subsystems/battle-formulas.md#block-roll)): traced under `LEGAIA_DIAG_BLOCKS`, a twelve-hit string on
  Che lands one beat (`106`) between two granted blocks and their holds.

The spell heal is not only a duel's. In a party fight that forbids running,
a caster with an affordable group heal casts it (Spoon restores ~1150 on
each of three members, Orb ~700) for any member under the line once the bag
holds no restorative - Gaza's second fight (`korb3` P2[2]) ran the bag dry
with every member's Spoon unspent - and ahead of the bag and of the Spirit
stance whenever two members are under it. The line there is three fifths of
the member's HP or the foe's party-wide hit with a quarter's margin,
whichever is higher: Zora (`taiku` P2[19]) hits all three for ~1150 a
round, two thirds of Noa's HP. One group heal a round is counted as landed
for the members after its caster, with the same backup rule as the items
below. A member whose spell list holds no damage spell still opens the
Magic window for its heal: the window's "nothing to cast" is remembered per
battle for damage spells only.

The MP for those heals is kept. Against a boss, a member that knows a group
heal casts damage spells only out of the MP above two casts of it; and on
the way to a boss a staged fight short of one is cast at only out of the
upper half of the pool, like a random encounter (`taiku`'s P1[2] fight
otherwise took Vahn from 197 MP to 24 two rooms before Zora). The field
upkeep keeps it too: on the way to a boss and at its door a dry bag does not
turn into field casts out of the whole pool (four door casts took Vahn from
197 to 17 before Zora), and the road leaves the bag's last three heals a
member for the boss (`son`'s nineteen Healing Berries were drunk on
`taiku`'s road). The shop buys one MP restorative a member, the best MP per
gold on the counter, right after those three heals.

The heals follow the bag. A second member backs up a committed heal while
someone stands within one party-wide hit of death (turn order is drawn per
round, so the first may act after the foe), but never with the same item
when the bag holds fewer than ten, and never on the member the first single
heal or revive is already for. A walk in a scene with a live fight-staging
band (`jagaroom` P2[9]) starts at full strength too, since the route to
another beat can cross the band.

The heals go to the light hitter. In a boss fight with allies, a member
leaves the round's heal - an item, or the group heal spell - to a member
still to commit whose turn is worth under two thirds of its own
(`heal_delegated`, `expected_turn`): the most a damage kind of its took this
battle, or, where it has measured nothing, its Miracle where the pool and
the gauge pay for it, else the presses the pool pays for. Read off what each
member had taken alone, a member that healed every round measured nothing
and was always the party's weakest swing: Vahn, Fury-boosted for his
Miracle, spent all of one stream's Zora fight (`taiku` P2[19]) on Spoons and
items while Gala swung for about 600, and the fight ran 25 rounds with three
members falling. Delegated, the same saves clear Zora in 8..14 rounds.

# Full-game ladder: guards and boss reads

Part of [the full-game ladder](../full-game-ladder.md): guards, boss cadence reads, the races and shield tells.

The fighter reads a boss from what it has done so far, as a player would, and decides from that
when to guard, heal, cure or save AP. The party is healed to full before a walk-on band or a talk
whose record, or a record it spawns, stages a fight. The general rules come first, then the race
against a timed finisher, then the bosses that need a rule of their own.

## Guarding

If an enemy charges for a turn before an attack, the hand guards on the turn of the attack. A capture-class charge body
(Xain's Bull Charge, PROT 0953) sets its caster's ability latch (`0x801C8FE0`) and deals no
damage, and the next cast through the body is the party-wide Terio Punch (power `0x274`), about
900 on each member of a party in the 800s.

### Reading a cadence

The fighter keeps each round's total party HP loss and looks for a pattern:

| Pattern | Reading | Example |
|---|---|---|
| heavy, quiet, heavy, quiet over the last four rounds, with no two heavy rounds in a row all battle | the coming round is heavy | Rogue alternates Element Change with a party-wide hit, by his picker's round parity |
| heavy, quiet, quiet, twice over six rounds | the round after the second quiet one is heavy | Dohati (`dohaty` P2[10]) breathes on the whole party every third round, about 780 a member |

On a heavy round a member takes Spirit instead of attacking if, after the round's committed heals,
the halved hit would leave it standing.

A foe without a pattern is guarded against only after a party-wide hit has taken two fifths of a
member or more (Van Saryu's Earthquake). A member that the same hit would drop, and that the guard
would save, then takes Spirit, before healing itself when no ally is worse off. Three exceptions
apply: not on the round after a heavy one from a foe that has never hit hard twice in a row, not
against a foe that announces its hit with a charge latch, and not on the round after a stance that
met no party-wide hit. The last is for Gaza's second fight (`korb3` P2[2]), whose party-wide hit
comes about every third round; a stance held every round heals nothing and deals nothing while his
single hits wear the party down.

### Remembering a lost attempt

The cadence needs four rounds, and Rogue (`rugi` P2[38], 28200 HP) does not always allow them. His
first party-wide hit, on the second stretch, takes about 1700 from members holding 1560..1802.
When it drops two of the three, the party revives one at a quarter of its HP per quiet round and
the next hit drops it again. So when a boss wipes the party and its rounds show party-wide hits on
every other stretch, on one parity and never twice in a row, the reload guards those stretches
from the first one, using the size of the hit it learned. This applies only to a reload of the
same segment against the same boss.

## Choosing an attack

A member's first attack against a boss is its Arts string, and a cast after that has to beat what
the string took (`arts_measured_first`, `wanted_spell`). MP comes out of the party's Spoons:
Gala's Gola Gola takes about 550 off Zora for 40 MP, and her five presses take about 620 for none.
Measured at level 33 against Zora: Vahn's Miracle about 2900, Noa's about 2200, Gala's Kemaro
about 2000 and Nova about 1100.

A cast that spends its MP and takes nothing off the foes is recorded as zero for that caster and
spell (`unlanded_cast`), so the Magic row no longer uses its estimate. The zero is left out of the
ratio that scales the caster's unmeasured spells, and it is not recorded in a round where a foe
lost HP that no seat can be credited with.

### Taking the stance for a Miracle

Nine presses cost 270 AP at 30 each, and a level-32 Vahn holds 198. The round after a Spirit turn
opens on `base * 7 / 5 + 8`, at most 288 ([the round AGL
restore](../../subsystems/battle-formulas.md#per-round-agl-restore-fun_801d88cc)), which is
enough. A member whose own pool is short therefore takes the stance one turn and types the Miracle
the next (`charges_miracle`), if the gauge will hold its price and it takes more than two strings
would. Vahn's takes about 2200 off Zora where a string takes 500, and the stance halves the damage
of the round it is held through. A Fury Boost, the Mystic Shield, the solo duels and the race
against Koru have their own rules.

## Curing a status

A status that takes a member out of the fight is cured before a heal (`wanted_cure_item`). Zora's
Glare turns a member to stone. Stone lasts the battle, its member deals nothing, and the `0x5A`
wipe scan counts it as down, so a party can wipe with two members at near-full HP and Medicine in
the bag. Medicine's class-3 arm stores the whole status word (`FUN_800402F4`, `0x80040E64..`), and
the member comes back with the HP it had, which is better than a revive. A heal goes first only
while a standing member is within one party-wide hit of death. A member at 0 HP takes no cure,
even if its status word shows every limb rotted, because the item window refuses it as a target.

## Racing a timed finisher

Koru (`nilboa` P2[20], monster `0xB6`, 20000 HP) has to be beaten within five rounds. He casts by
the battle-mode counter: `0xA2`, `0xA3`, `0xA4`, `0xA5` on modes `0..=3`, each taking 500..700 off
one member, then Dead End Crisis (`0xA1`), which in this fight writes a flat 9999 to every party
seat. The scene has no scripted-loss latch.

The hand fights him without heal turns (`racing_a_finisher`). It heals only when a member who
types a Miracle would not live through Koru's biggest hit so far, and never on the finisher's own
round. In the seated tier, a beat whose band stages a fight first tops up a party that is not near
full, as the pad walk does, and both passes reload a boss wipe with a fresh hand up to
`PAD_WIPE_ATTEMPTS` times.

### What the turns are worth

A Miracle Art costs 99 AP (`11 x 9`, ordinal 0 of the bank's walk), and the queue builder checks
it as it goes (`FUN_801EED1C`,
[`arts-command-gauge.md`](../../subsystems/arts-command-gauge.md#what-an-art-costs-in-ap)): typed
with less than 99, all nine arrows stay plain swings. A member earns about a hundred AP over the
race, `+8` an action and a third of the gauge for a hit of a quarter of its HP, so nobody types
one every round. Against Koru at level 32:

| Turn | Damage |
|---|---|
| Miracle (99 AP) | about 2600..4500 |
| Super Art (54 AP) | about 1200 |
| nine plain presses of Low (no AP) | about 1000..1750 |

### How the hand plays it

- **It reads the gauge before typing** (`spirit_pays`, the builder's own test over
  `legaia_art::tokenize_bank_gated`), so no plan names an art that the gauge cannot pay. A plain
  swing goes Low, the command with the largest power scalar (`0x801F64EC`: Left 12, Right 18, High
  20, Low 22). For Vahn Low beats the arm by 1750 to 1050; for Noa they are level.
- **It saves AP.** A member whose pool can type the Miracle swings until it has 99. One whose pool
  never can has nothing to save for, so Gala spends hers on Arts, about 1000 from five presses
  against 480 from plain swings.
- **It plans each turn over the rounds that are left**
  ([`fight_race.rs`](../../../crates/engine-shell/tests/full_game_ladder/fight_race.rs),
  `race_choice`). The options are Attack (the Miracle where pool and gauge pay for it, else the
  presses the pool pays for), an affordable damage spell, a Fury Boost, an MP drink, the Spirit
  stance and the Point Card. The planner tries every sequence up to the finisher and takes the
  first step of the one that deals the most. It carries the pool (a boost raises every later
  round's to `base * 7 / 5 + 8`), the gauge (`+8` an action, `+0x20` the stance, about a tenth a
  round from Koru's hits) and the MP from turn to turn. The finisher's own round counts a quarter,
  because the party gets it only when it acts before Koru. Giving a Power Elixir to another member
  is weighed against a fifth of that member's strikes after this round.
- **It measures what it plans with** (`RACE_SEEN`). Each race action records its damage per member
  and kind (the Miracle, one press of any other entry, each spell), except a kill's capped hit,
  and the record is kept for the next attempt. Until a kind is measured, a spell is priced at the
  middle of its own roll through the port's kernels (`FUN_801DD0AC`'s summon branch, the scale
  `FUN_801DD864`, the finisher `FUN_801DDB30`), a Miracle at sixteen times the member's attack,
  and a press at seven tenths of it.
- **It boosts the member who types.** Each Power Elixir raises the attack scalars again
  ([`item-effect-table.md`](../../formats/item-effect-table.md#stat-up--buff-items-class-567)),
  and an Arts hit is `Offense - Defense`, so Vahn's Miracle goes from about 3100 to about 7000
  after two and 10700 after four. They are handed out in the opening rounds, and Koru usually
  falls in the fourth.
- **It strikes with the Point Card**, for `min(bank, 9999)` off the shop-points bank
  ([`item-effect-table.md`](../../formats/item-effect-table.md)), as one of the options. Outside a
  race the card is used whenever its strike beats the member's own turn (`wanted_point_card`, in
  any fight that forbids running).

### Preparing at the door

- **Levels** (`pad_grow_for_race`). A member within 8 AGL of the 188 that a Fury Boost needs for
  nine presses fights the scene's encounters first, and within 12 (about three levels) after a
  lost race. One further off (Gala at 172) stays a caster. These walks keep a third of the
  stretch's budget for the race and stop when they reach it, and none starts with the bag at its
  heal reserve (three heals a member), because there is no bed or shop behind Koru's door. They
  fight what they meet, since a fled fight gives no EXP and still costs items and MP.
- **Equipment** (`race_goods_plan`, `race_ahead`), at the beat whose formation row seats Koru or
  where a race was lost (`RACE_LOST`). Each member who can type a Miracle under a Fury Boost takes
  Maximum AP, AP Used Down, ATK Boost, Arts Power and the AP Boosts from the bag and from whoever
  cannot, and keeps any AGL Boost, which pays for the nine presses (Vahn 169 without it, 202 with
  it, at retail's level 25). AP Used Down lowers Vahn's Miracle to 45 AP, which gives two or three
  in the race instead of one.
- **AP** (`pad_charge_for_race`, `race_ahead`), on the first attempt too. The gauge carries
  between fights through the record's AP cell, so the hand walks the scene's encounters and takes
  the Spirit stance (`+0x20` a turn) until every member who types holds 99. A party that arrives
  from the duels holds 30..60 AP, which puts the first Miracle in the third round instead of the
  first. The stance deals nothing and costs no MP, so a charging party flees past half its HP and
  starts each walk healed. This runs at any MP, after the levels, whose fights spend MP; the party
  is healed after both, by spells where the bag runs short.

A boss above 15000 HP is also treated as a race for what its members save in the fight
(`long_boss`), but not for these walks ([arriving at a boss](story-waits.md#arriving-at-a-boss)).

## Bosses with rules of their own

### Songi in `noaru`

This fight (P2[30], `3E FF 04`, formation F4, monster 179, 48000 HP) is not a scripted loss. The
band raises no scripted-loss latch (system flag `0`) before the battle op, and the 1 HP that a
wiped party is left with is the normal floor of a lost fight
([battle-round-loop.md](../../subsystems/battle-round-loop.md)). The loss is a game over, and the
band, whose C1 gate `0x448` was raised on the way in, spawns again on the reload. Songi hits one
member a round for 1260..2380 and never the whole party.

The party's level decides it. The retail party reaches Biron's castle at 50..53, which is why the
run's level target looks that far ahead ([how the continuous hand plays](continuous-hand.md)). One
spell also takes very different amounts from two casters: Slippery (`0x92`) takes 3171 off Songi
from Gala and 862 from Vahn. Gala held it at magic level 7 and Vahn at 3, which scales the
attacker's roll by 1.75 and 1.25 before the defender's is subtracted, so a roll of about 4600
against a defence of about 4900 gives those results
([battle-formulas.md](../../subsystems/battle-formulas.md#scale---fun_801dd864-and-the-element-matrix)).

### The Mystic Shield fight

Monster `0xB4` (the `chitei2` P2[13] fight) starts behind a Mystic Shield that halves every hit on
it. Its pick arm (`FUN_801E9FD4`, `monster_ai::decide`) rolls Evil Seru Magic (`0xAD`) one time in
three only once the shield is down (at half HP), on the odd values of the per-round battle-mode
counter, and while it holds the 255 MP the cast costs. The cast's flurry and burst together take
about 1900 from each member of the anchor's lv30 party, more than any member holds, and about half
that in the Spirit stance. So on the rounds when the cast can come, every member above 55% of its
HP takes Spirit and the others are healed; the party attacks on the even rounds.

The shield also stops every plain swing (`FUN_801EC3E4`, `0x801ECA84..0x801ECAF8`, a clip below
`0x10`), and an art passes at half damage. A member saving Spirit for the Miracle (`long_boss`)
therefore takes the stance behind the shield until the gauge is full enough
(`wants_miracle_stance`), which earns `+0x20` a turn instead of `+8`.

### The evolved Cort

Monster `0xB5` (`jouine` P2[5]'s fight) announces its heavy cast. It casts Ultra Charge (`0xA5`)
on itself one turn in four while it holds 200 MP, which raises the phase word `DAT_801C8FE4`. Its
next turn lowers the word and casts `0xB4` on the whole party, about 3100 a member at level 53,
more than Noa's whole bar. While the word is up, a member takes Spirit if the stance lets it live
and the unguarded cast would leave it under the boss heal line with an eighth's margin, since the
cast varies by a fifth between members and casts (`wants_cort_guard`; before the cast has landed
once, every member above a quarter of its bar). A member left under that line would spend its next
turn on a heal anyway, so the stance costs no attack.

Its other party-wide cast, `0xB6` (255 MP, about 2400 a member, on odd battle-mode rounds below
half HP), comes without warning and is healed afterwards.

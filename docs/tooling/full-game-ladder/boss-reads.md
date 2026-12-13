# Full-game ladder: guards and boss reads

Part of [the full-game ladder](../full-game-ladder.md): guards, boss cadence reads, the races and shield tells.

A foe that winds up is guarded against the turn its blow lands: a
capture-class charge body (Xain's Bull Charge, PROT 0953) sets its caster's
ability latch (`0x801C8FE0`) and deals nothing, and the next cast through the
body is the party-wide Terio Punch (power `0x274`), which reaches about 900
on each member of a party in the 800s. A talk whose record, or a record it
spawns, stages a fight is walked into at full strength, as a stager is.

The fighter also reads a boss's cadence the way a player does. It keeps each
round's total party HP loss, and when the last four rounds went heavy, quiet,
heavy, quiet (no two heavy rounds back to back all battle), the coming round
is the heavy one: a member whose HP, once the round's committed heals land,
the guard's halving lets live through it takes Spirit instead of attacking
(Rogue alternates Element Change with a party-wide hit, off its picker's
round parity). A cycle of three reads the same way over six rounds - heavy,
quiet, quiet, heavy, quiet, quiet - and guards the round after the second
quiet one: Dohati (`dohaty` P2[10]) breathes on the whole party every third
round, about 780 a member. A foe on any other cycle gets no guard on cadence, but once a
party-wide hit has taken two fifths of a member or more (Van Saryu's
Earthquake), a member that hit would drop and the guard would not takes
Spirit, ahead of healing itself when no ally is worse off; not on the round
after a heavy one from a foe that has never hit hard twice running, never
against a foe that telegraphs its hit with a charge latch, and not again on
the round after a stance that met no party-wide hit. The last clause is for
Gaza's second fight (`korb3` P2[2]), whose party-wide hit lands about every
third round: held round after round, the stance heals nothing and deals
nothing while its single hits wear the party down.

The cadence read needs four rounds, and Rogue (`rugi` P2[38], 28200 HP) does
not always leave them: its first party-wide hit, on the second stretch, takes
about 1700 from members holding 1560..1802, and when it drops two of the three
the party revives one at a quarter of its HP per quiet round into the next
hit, which drops it again. A lost attempt is therefore remembered: when a boss
wipes the party and its round history (the stretch the wipe ended included)
shows party-wide hits on every other stretch, on one parity, never two in a
row, the reload guards that boss's heavy stretches from the first one, sizing
the threat by the hit it learned. Only a reload of the same segment against
the same boss uses it.

Songi in `noaru` (P2[30], `3E FF 04`, formation F4, monster 179, 48000 HP)
is a real fight, not a scripted loss. The band raises no scripted-loss latch
(system flag `0`) before the battle op, and the party that "wipes" at 1 HP
apiece is the annihilated arm's unconditional floor
([battle-round-loop.md](../../subsystems/battle-round-loop.md)), so the loss is
a game over and the band, its C1 gate `0x448` raised on the way in, spawns
again on the reload. Songi hits one member a round for 1260..2380 and never
the party at once. The same spell is not the same hit from every caster:
Slippery (`0x92`) takes 3171 off Songi from Gala and 862 from Vahn. The gap is the formula's
([battle-formulas.md](../../subsystems/battle-formulas.md#scale---fun_801dd864-and-the-element-matrix)):
Gala held Slippery at magic level 7 and Vahn at 3, which scales the attacker
roll by 1.75 and 1.25 before the defender roll is subtracted, so a common
roll of about 4600 against a defence of about 4900 gives 3171 and 862.
A cast that spends its MP and takes nothing off the foes is a measurement
too: the round's command window records a zero for that caster and spell
(`unlanded_cast`), so the Magic row stops scoring it at its estimate. The
zero is kept out of the ratio that scales the caster's unmeasured spells,
and is not recorded in a round where a foe lost HP that no seat could be
credited with.

What decides this fight is the party's level: the retail party reaches
Biron's castle at 50..53 and fights Songi well past 40, which is why the
run's level target looks that far ahead
([how the continuous hand plays](continuous-hand.md)).

Koru (`nilboa` P2[20], monster `0xB6`, 20000 HP) is a race. Its pick arm casts by the
battle-mode counter - `0xA2`, `0xA3`, `0xA4`, `0xA5` on modes `0..=3`, then
Dead End Crisis (`0xA1`), which in this fight writes a flat 9999 to every
party seat - and the scene runs it with no scripted-loss latch, so the party
must deal 20000 inside five rounds while each round's cast takes 500..700 off
one member. The hand fights it without heal turns (`racing_a_finisher`), and
spends a turn on a heal only when a Miracle typist would not live through
Koru's biggest hit so far, never on the finisher's own round. A seated beat
whose band stages a fight tops a party not near full up first, as the pad walk
does, and both passes reload a boss wipe with a fresh hand up to
`PAD_WIPE_ATTEMPTS` times.

The race is won on Spirit as much as on damage. A Miracle Art's price is 99 AP
(`11 x 9`, ordinal 0 of the bank's walk) and the queue builder asks for it in
the walk (`FUN_801EED1C`, [`arts-command-gauge.md`](../../subsystems/arts-command-gauge.md#what-an-art-costs-in-ap)): typed short of 99, the walk ends and all nine arrows
stay plain swings. A member earns about a hundred over the race, `+8` an action
and a third of the gauge for a hit of a quarter of its HP, so no member types one
every round. Against Koru at level 32 a Miracle deals about 2600..4500, a Super
(54 AP) about 1200, nine plain presses of Low about 1000..1750 for no AP at all.
So the hand:

- Reads the gauge before typing (`spirit_pays`, the builder's own gate over `legaia_art::tokenize_bank_gated`). No fight's plan names an art the gauge cannot pay, and a plain swing goes Low, the command with the largest power scalar (`0x801F64EC`: Left 12, Right 18, High 20, Low 22). Low beats the arm for Vahn by 1750 to 1050 and draws level for Noa.
- Saves its AP in a race: a member whose pool can type the Miracle swings until 99 is up. A member whose pool never can has nothing to save for, so Gala's Spirit buys Arts, about 1000 from five presses against 480 from plain swings.
- Plans each member's turn over the rounds the finisher leaves
  ([`fight_race.rs`](../../../crates/engine-shell/tests/full_game_ladder/fight_race.rs),
  `race_choice`). At its command window a member's options are Attack (the
  Miracle where the pool and the gauge pay for it, else the presses the pool
  pays for), a cast of a damage spell the MP pays for, a Fury Boost, an MP
  drink, the Spirit stance and the Point Card. The planner walks every sequence
  of them to the finisher, carrying the pool (a boost raises every later round's
  to `base * 7 / 5 + 8`), the gauge (`+8` an action, `+0x20` the stance, about a
  tenth a round from Koru's hits) and the MP from turn to turn, and takes the
  first step of the sequence that deals the most; the finisher's own round
  counts a quarter, since it is the party's only when it acts ahead of
  Koru. A Power Elixir handed to another member is weighed against a fifth of
  that member's strikes after this round. So a boost is taken on whichever turn
  the rounds it leaves repay it, and a cast is priced on the casts the MP will
  really pay for.
- Measures what it plans with (`RACE_SEEN`): each race action records its damage per member and kind (the Miracle, one press of any other entry, each spell), the kill's capped hit excepted, and the record outlasts the attempt. Until a kind is measured a spell is priced at the middle of its own roll through the port's kernels (`FUN_801DD0AC`'s summon branch, the scale `FUN_801DD864`, the finisher `FUN_801DDB30`), a Miracle at sixteen times the member's attack and a press at seven tenths of it.
- Ramps the typist. Each Power Elixir ramps the attack scalars again
  ([`item-effect-table.md`](../../formats/item-effect-table.md#stat-up--buff-items-class-567)),
  and an Arts hit is `Offense - Defense`, so Vahn's Miracle of about 3100 is about 7000
  after two ramps and 10700 after four. The planner hands them out in the
  opening rounds and the boosted typist's Miracles carry the race, Koru
  usually falling in the fourth round.
- Strikes with the Point Card, `min(bank, 9999)` off the shop-points bank ([`item-effect-table.md`](../../formats/item-effect-table.md)), as one of those options; outside a race the card is taken whenever its strike beats the member's own turn (`wanted_point_card`, any fight that forbids running).
- Grows a Miracle wearer into a typist at the door of a race (`pad_grow_for_race`): one within 8 AGL of the 188 a Fury Boost needs for nine presses walks the scene's encounters before the hand dresses, since the dress plan reads who types, and after a lost race one within 12 (about three levels). A wearer further off (Gala at 172) is left a caster.
  The growing keeps a third of the stretch's budget for the race, and that reserve bounds each outing as well as the start of one: an outing walks against a deadline a third short of the stretch's, and reaching it ends the growing, not the stretch.
  Nor is an outing begun with the bag at its heal reserve (three heals a member): Koru's door has no bed or keeper behind it.
  Its outings fight what they meet, as training does, though the walk is a boss's lead-in, where every other walk runs: a fled fight earns no EXP and still spends the bag and the MP.
- Dresses at the door of a race (`race_goods_plan`, `race_ahead`): at the beat whose staged formation row seats Koru in the scene's formation table, or the beat a race was lost at (`RACE_LOST`).
  Dressed, each member who can type a Miracle under a Fury Boost takes Maximum AP, AP Used Down, ATK Boost, Arts Power and the AP Boosts from the bag and from whoever cannot, keeping any AGL Boost, which is what pays for the nine presses (Vahn 169 without it, 202 with it, at retail's level 25). AP Used Down makes Vahn's Miracle 45 AP, which is two or three in the race where an undressed run has one.
- Walks in charged at the door of a race against a timed finisher (`pad_charge_for_race`, `race_ahead`), the first attempt included. The gauge carries between fights through the record's AP cell, so where the scene rolls encounters the hand walks them first, taking the Spirit stance (`+0x20` a turn) until every typist holds 99, with no art spending what the turns earn. A party that walks into Koru off the duels holds 30..60 AP, and in a race that is the difference between a Miracle in the first round and one in the third. The stance deals nothing and costs no MP, so a charging party flees past half its HP, starts each outing healed, and meets the boss healed, by the casters' spells where the bag runs short.
  The charge runs at any MP and after the growing, whose fights spend MP, and the party is healed after both.
  A boss above 15000 HP is a race too for what its typists save in the fight (`long_boss`), but takes no walk ([arriving at a boss](story-waits.md#arriving-at-a-boss)).

A status that takes a member out of the fight is cured ahead of a heal
(`wanted_cure_item`). Zora's Glare turns a member to stone: Stone lasts the
battle, its member deals nothing, and the `0x5A` wipe scan counts it as down, so
a party can wipe with two statues holding near-full HP and Medicine in the bag.
Medicine's class-3 arm stores the whole status word (`FUN_800402F4`,
`0x80040E64..`), and the member comes back with the HP it was Stoned at, which
beats any revive. The heal arm goes first only while a standing member sits
within one party-wide hit of death. A member down at 0 HP takes no cure even
when its status word still shows every limb rotted: the item window's target
step refuses the confirm on it.

Against a boss a member's first attack is its Arts string, and a cast after that
has to beat what the string took (`arts_measured_first`, `wanted_spell`). The MP
is the party's Spoons, and Gala's Gola Gola takes about 550 off Zora for 40 MP
where her five presses take about 620 for none. Measured at level 33 against
Zora: Vahn's Miracle about 2900, Noa's about 2200, Gala's Kemaro about 2000 and
Nova about 1100. A race keeps its own sum (`race_choice`).

One boss's tell is its shield. Monster `0xB4` (the `chitei2` P2[13] fight)
opens behind a Mystic Shield that halves every hit on it, and its pick arm
(`FUN_801E9FD4`, `monster_ai::decide`) rolls Evil Seru Magic (`0xAD`) one time
in three only once the shield is down (at half HP), on the odd values of the
per-round battle-mode counter, and while it holds the 255 MP the cast spends.
The cast lands a flurry and a burst that together take about 1900 from each
member of the anchor's lv30 party - more than any member holds - and about
half that in the Spirit stance. So once the shield has dropped, on the rounds
the cast can come, every member above 55% of its HP takes Spirit; the others
are the heal arm's, and the even rounds are the party's to act on.

The evolved Cort (monster `0xB5`, `jouine` P2[5]'s fight) tells its heavy
cast the same way a capture body does. Its pick arm casts Ultra Charge
(`0xA5`) on itself one turn in four while it holds 200 MP and counts the phase
word `DAT_801C8FE4` up; its next turn counts the word down and casts `0xB4` on
the whole party, about 3100 a member at level 53, more than Noa's whole bar.
On a round the word is up, a member the stance lets live takes Spirit when the
cast, unguarded, would leave it under the boss heal line with an eighth's margin
(`wants_cort_guard`; before the cast has landed once, every member above a
quarter of its bar). A member left under the line spends its next turn on a
heal, so the stance costs no turn it would have swung; the margin is there
because the cast's share swings by a fifth between members and casts. Its other party-wide cast, `0xB6` (255 MP, about 2400 a
member, on odd battle-mode rounds below half HP), comes unannounced and is
the heal arm's.

The shield also stops every plain swing whoever swings it (`FUN_801EC3E4`,
`0x801ECA84..0x801ECAF8`, a clip below `0x10`), and an art passes at half damage.
A member keeping its Spirit for the Miracle (`long_boss`) would otherwise type
nine plain presses for nothing, so behind the shield it takes the stance until
the gauge pays (`wants_miracle_stance`): `+0x20` a turn where a swung action
earns `+8`, and half of the foe's round.

Against any boss the stance also buys the Miracle's pool (`charges_miracle`).
Nine presses cost 270 AP at 30 each, and a level-32 Vahn holds 198. The round
after a Spirit turn opens on `base * 7 / 5 + 8`, at most 288
([the round AGL restore](../../subsystems/battle-formulas.md#per-round-agl-restore-fun_801d88cc)),
which pays. So a member whose own pool is short takes the stance one turn and
types the Miracle the next, when the gauge will hold its price and it takes more
than two strings would: Vahn's takes about 2200 off Zora where a string takes 500,
and the stance halves the round it is held through. A Fury Boost, the Mystic Shield, the solo
duels and the race against Koru keep their own rules.

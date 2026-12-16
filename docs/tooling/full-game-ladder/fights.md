# Full-game ladder: how fights are played

Part of [the full-game ladder](../full-game-ladder.md): the fighter's turn, random encounters and tick caps.

Battles are fought through the command ring, one pad edge at a time.

## The fighter's turn

For each member, in order of priority:

1. **Revive.** A member who is down gets a revive.
2. **Heal.** A member in danger gets a heal: a party heal when two or more are in danger, else the smallest single heal that lifts the worst-off member clear (in a solo duel, clear after the foe's next round too - see [Guards and boss reads](boss-reads.md)), aimed at that member. Heals the round's earlier members already committed count as landed, so two members never spend their turns on one wound.
3. **Cast.** Otherwise a member with an affordable damaging Seru spell casts the strongest one. If
   the command ring answers Magic by opening again (a fight whose special word forbids the Ra-Seru
   chip, or a caster with no spell session), the fighter retries for two seconds and then not
   again in that battle.
4. **Attack.** Otherwise it attacks through `Command`, entering the longest art that its command
   pool pays for and spending the rest on plain directions. Whether a matched art fires is decided
   by the queue builder from the Spirit gauge. The plan runs up to nine commands, the length of
   each character's Miracle Art.

### Rotted limbs

A member with all three limbs rotted (`+0x16E & 0x38`) takes the Spirit stance, because the ring
refuses its Attack entry (`FUN_801D0748`, `0x801D1560`) and stays open. A fighter that kept
pressing Attack left Sol's fights against monster 120 unresolved. This applies to a finishing blow
too.

With one or two rotted limbs the entry opens but refuses their directions (Left for `0x08`, Right
for `0x10`, Up and Down for `0x20`; `rot_blocks`, `0x801D1E60..0x801D1F7C`), so the plan uses only
the open ones. A plan that included a rotted arm waited for a Left that never registered, and a
`jouinc` fight after a party-wide Rot ran out of budget.

### Plain strings and target height

A party swing whose power byte cannot reach the target's record `+0x1E` class misses
(`FUN_801EC3E4`, `0x801EC488..0x801EC554`, [the limb-vs-height
miss](../../subsystems/battle-formulas.md#the-limb-vs-height-miss)), and the action ends with it.
Against a class-2 foe a whole string of Low does nothing. A player sees "Miss" on the first swing;
the hand reads the class and enters High there and Low everywhere else (`plain_order`). Zora and
`taiku`'s monsters 112 and 91 are class 2.

### When a member is in danger

A standing member is in danger when it is either:

- under 45% of its HP - three fifths against a boss of eight times the party's largest HP or more, whose party-wide hit is unseen until it lands; or
- unable to take another loss the size of the biggest it took this battle between two of the
  party's command windows. That is measured per round and not per hit, because a fast foe acts
  twice in one, and a cast's flurry and burst are separate HP writes.

## Random encounters

A random encounter that interrupts a pad-tier walk is fled (the round prompt's Run), unless the
fight forbids running. The same applies to one that starts while a script carries the party across
a region with encounters, which is recognised by the region counter moving with no scripted
formation armed (`jouinb` P2[6], the rapids, starts several on one ride).

- After two failed runs with nothing to heal with, against foes whose combined max HP is at most
  four times the party's, the hand fights instead. A lone chapter-1 Vahn on `map01` can fail to
  flee a pair of 99 HP monsters six rounds running. A failed run is a round in which a member
  chose Run and the battle went on; rounds spent fighting or healing do not count.
- A member in danger is healed before the run, unless the foes' last round took half or more of
  what the party still holds, since healing cannot keep up with that.

The foe row of a `[battle]` line lists every seated monster, and it can grow during a fight: a Green Slime's Divide seats a clone behind the monsters already there ([`cast-module.md`](../../subsystems/cast-module.md), `World::apply_glare_divide_split`), up to the five monster seats. A two-monster `map01` formation that ends as `mobs[0/76 0/69 69/69 69/69]` is the Gobu Gobu and the first slime dead and two clones standing, not a second formation.

## Tick caps

A fight runs at least 60 000 ticks and goes on past that while a foe's HP is still dropping, up to 600 000. It is unresolved only once 36 000 ticks pass with no foe losing HP (`BATTLE_TICKS`, `BATTLE_STALL_TICKS`, `BATTLE_TICKS_CAP`).

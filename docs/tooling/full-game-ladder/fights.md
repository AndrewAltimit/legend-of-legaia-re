# Full-game ladder: how fights are played

Part of [the full-game ladder](../full-game-ladder.md): the fighter's turn, random encounters and tick caps.

A battle is fought through the command ring, one pad edge at a time, by a fighter shaped like a player.

## The fighter's turn

For each member, in order of priority:

1. **Revive.** A member who is down gets a revive.
2. **Heal.** A member in danger gets a heal: a party heal when two or more are in danger, else the smallest single heal that lifts the worst-off member clear (in a solo duel, clear after the foe's next round too - see [Guards and boss reads](boss-reads.md)), aimed at that member. Heals the round's earlier members already committed count as landed, so two members never spend their turns on one wound.
3. **Cast.** Otherwise a member with an affordable damaging Seru spell casts the strongest one. A command ring that answers Magic by reopening itself (a fight whose special word forbids the Ra-Seru chip, or a caster with no spell session) is asked for two seconds and then not again that battle.
4. **Attack.** Otherwise it attacks through `Command`, entering the longest art its command pool pays for and spending the rest on plain directions. Whether a matched art fires is the queue builder's call, out of the Spirit gauge. The plan runs up to nine commands, the length of each character's Miracle Art. A member with all three limbs rotted (`+0x16E & 0x38`) takes the Spirit stance instead: the ring refuses its Attack arm (`FUN_801D0748`, `0x801D1560`) and stays up, and a fighter that kept pressing it left Sol's fights against monster 120 unresolved. The finishing blow is no exception: a fully rotted member passes on it.

   One or two rotted limbs leave the entry open but refuse their own directions (Left for `0x08`, Right for `0x10`, Up and Down for `0x20`; `rot_blocks`, `0x801D1E60..0x801D1F7C`), so the plan keeps to the open ones: a plan through a rotted arm waited on a Left that never landed, and a `jouinc` fight after a party-wide Rot ran out its budget with the entry half typed.

A plain string goes where it can land. A party swing whose power byte cannot reach the target's record `+0x1E` class misses outright (`FUN_801EC3E4`, `0x801EC488..0x801EC554`, [the limb-vs-height miss](../../subsystems/battle-formulas.md#the-limb-vs-height-miss)), and the action ends with the swing: a class-2 foe takes nothing from a whole string of Low. Retail shows the "Miss" a player reads off the first swing; the hand reads the class it stands for and strings High there, Low everywhere else (`plain_order`). Zora and `taiku`'s monsters 112 and 91 are class 2, and a hand keeping its Spirit typed nine Low into Zora for 0 damage, every time.

A member is **in danger** when it is standing and either:

- under 45% of its HP - three fifths against a boss of eight times the party's largest HP or more, whose party-wide hit is unseen until it lands; or
- unable to take another loss the size of the biggest it took this battle between two of the party's command windows. That is a round, not a hit: a fast foe acts twice in one, and a cast lands its flurry and its burst as separate HP writes.

## Random encounters

A random encounter that interrupts a pad-tier walk is fled (the round prompt's Run), unless the fight forbids running. So is one the region roll raises while a script carries the party across a rolling region - the tick's step moved the region counter with no scripted formation armed (`jouinb` P2[6], the rapids, rolls several on one ride).

- After two failed runs with nothing to heal with, against foes whose combined max HP is at most four times the party's, the hand fights instead. A lone chapter-1 Vahn on `map01` can fail to flee a pair of 99 HP monsters six rounds running. A failed run is a round in which a member committed Run and the battle went on; a round the hand fought or spent healing is none. Counted by rounds instead, a `concnow` pair the continuous hand took as winnable and fled once read as fled twice, and the last member standing healed into the pair's hits until the party wiped.
- A member in danger is healed before the run, unless the foes' last round took half or more of what the party still holds: a heal does not win that race, and the run is the better draw.

The foe row of a `[battle]` line lists every seated monster, and it can grow during a fight: a Green Slime's Divide seats a clone behind the monsters already there ([`cast-module.md`](../../subsystems/cast-module.md), `World::apply_glare_divide_split`), up to the five monster seats. A two-monster `map01` formation that ends as `mobs[0/76 0/69 69/69 69/69]` is the Gobu Gobu and the first slime dead and two clones standing, not a second formation.

## Tick caps

A fight runs at least 60 000 ticks and goes on past that while a foe's HP is still dropping, up to 600 000. It is unresolved only once 36 000 ticks pass with no foe losing HP (`BATTLE_TICKS`, `BATTLE_STALL_TICKS`, `BATTLE_TICKS_CAP`).

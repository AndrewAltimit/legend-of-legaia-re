# Full-game ladder: the seated tier

Part of [the full-game ladder](../full-game-ladder.md): seated traversal, the beats pass, latches and talk-carried hops.

## Seated traversal

Seated traversal follows the route hop by hop. On a field scene it seats
the player one tile off a walk-on door and then onto it, so the engine's own
tile-change dispatch fires the door record; on an overworld it seats the
player on the installed portal. Scripted departures along the way are
followed. The engine does the scene change; the ladder only places the player.
A hop that still fails after the scene's beats have run marks its edge dead,
and the route is recomputed around it when another way exists: `station`'s
only `0x3F` to `map03` is P2[23], the chapter-3 cart crash, which the entry
script spawns only while `0x36C` is clear, so later crossings go through the
ticket talk's hop to `station3`.

## The beats pass

The **beats pass** runs once per scene visit - in the pad tier, again when
the story came back to the scene with new flags (`retona`: the Songi fight,
the `P0[1]` -> P2[17] hop to `map02` and P2[10]'s carry back, then the summit
scene P2[18], before the summit's wall switches P2[4] / P2[5] open the way
down; the flags it compares leave out the scene-transition scratch band
`0x522..=0x531`, which every scene's system loop moves as it watches the
player, and are read a game frame after the pass ends, once the scene's own
scripts have taken the frame they are owed) - when the scene is the target and its
reach flags are unset, at a waypoint, or when a hop's door does not fire. It
approaches every boss stager whose park gate is clear (the touch dispatch runs
its placement record) - every round, until a contact gains nothing, since a
stager's record is often a staged conversation (`tunnelc` P1[4], Xain) - and
plays four kinds of beat in rounds, repeating
while a round still gains flags, since each unlocks the other:

- **Talks.** A talk NPC is spoken to when its own partition-1 record, or a
  partition-2 record it spawns (op `0x44`, followed three levels), cleanly
  SETs a still-clear flag the next anchor carries. The hand stands on a tile
  beside the NPC, faces it so the retail interact probe (64 units ahead, the
  72-unit box) lands on it, presses Cross, pages the conversation to its end
  and steps back off, so the pulsing confirm cannot re-open the same talk.
  A talk that hands the frame to a record it spawned stays put instead: the
  beat owns the player (`station`'s P2[19] walks it from the counter to the
  cart).
  A record that branches on where the player stands is tried from each side.
  A venue cabinet - a record that runs the minigame door-warp (`3E` with
  `op0 >= 100`), `balden` P1[24]'s slot machine among them - is never a
  talk beat: the flags it raises are the minigame's.
- **Walk-ons.** The ladder steps onto every gate-1 walk-on tile whose
  partition-2 record the live flags let spawn and that is not a door. The
  tile must be the record's own - the dispatch takes the first
  primary-then-fallback entry on a tile - and the approach tile must carry no
  trigger of either kind, or a kind-0 teleport there arms a warp that carries
  the player off the tile under test.
- **Object doors.** A `.MAP`-bound partition-0 door record branches on the
  story flags, and one arm may run op `0x44` in place of its teleport. When
  that arm, resolved against the live flags, spawns a partition-2 record, and
  the door's own record or the spawned one (itself or through what it
  spawns) sets a wanted flag, the hand is seated on the door and nudges the
  pad, so the locomotion's own touch dispatch posts the contact. `town01`
  P0[29], Vahn's front door, spawns the P2[5] night beat that sets `0x227`
  once `0x226` is up - the flag the spar's post-fight branch in P1[10] tests.
- **Props.** A placed prop whose own bind record cleanly SETs a wanted flag,
  or spawns a partition-2 record that does (op `0x44`, three levels) - the
  latch rule below applies to the prop's record as to a talk's. `rikuroa`
  P0[2], the Genesis Tree, is the spawn case: examining it after Caruban
  spawns P2[53], which raises `0x28A` and carries the party down to `map01`.
  An interact-gated one (the cupboard class, contact result bit `1`) is
  examined the way a talk is: stand beside it, face it so the prop arm of the
  facing probe lands on its box, press Cross and page what opens - `chitei2`
  P0[33], a transport switch, raises the `0x4F0` that the P2[11] walk-on
  setting `0x470` waits on. A touch-class one (a door, bit `4`) is walked
  into from a tile beside it - `town0d` P0[1], the house door, sets `0x3B9`
  and spawns the P2[28] night scene.
  A prop whose touch moves its flags and still leaves the next anchor's
  wanted flag clear is a **dial**: it is touched again, after a short
  settle, until every flag its touches have moved agrees with the next
  anchor, up to six touches. `stone`'s four statues each step through four
  facings (`0x1D8..0x1DB`, `0x1DC..0x1DF`, `0x1E0..0x1E3`,
  `0x1E4..0x1E7`), and the way to `tunnela` opens on one combination;
  touched once a round, all four turned in step and the pass ran out of
  fresh flags short of it on half the dealt streams.
  A prop whose touch raised a flag its own record tests and never lowers,
  and lowered none, is **staged**: it is touched again while it still sets a
  wanted flag, even when every flag it moved agrees with the anchor. `vell`
  P0[1], the Bridge Grass, raises the first-visit `0x460` on the first
  examine and asks for the Fertilizer (`0x2AE`) only on the next. A dial
  lowers the old facing as it raises the new one, and a switch lowers on its
  next press what it raised (`taiku`'s switch at (69, 46), `0x386`), so
  neither is staged: pressed six times, that switch left the way out of
  Zora's castle shut and the escape clock ran out.

## Beats the ladder skips: latches

A beat is skipped when its record, itself or through a record it spawns, sets
a **latch** - a flag some partition-2 C1 gate of the scene reads - that the
next anchor does not carry: retail had not played it, and its latch shuts the
record the story takes (`conc2` P2[12] latches `0x3E1`, the C1 gate of the
`juui1` hand-off P2[20], and the walk-on P2[11] spawns P2[12] as its
epilogue). Three shapes are not overreach. A record that raises a
still-clear flag the next anchor carries - itself, through what it spawns,
or through the sequel the entry script spawns on a flag one of them raises
before a fight - is the beat retail played, its latch a hold or another
branch's: `nilboa` P2[20] holds `0x00F` (the C1 gate of the stepping-stone
hops) for its jump down to Koru, and its chain (P2[21], then P1[0]'s P2[25]
on `0x47A`) raises `0x56D`; `concnow` P2[15] raises `0x3EF` and jumps past
the `0x3D2` arm. `0x56D` is also one phase of `map03` P1[1]'s one-hot word
`0x56D..0x570` (Zora's Floating Castle's seat), which every overworld entry
steps round, so a phase already up counts as clear here: a run that sat on
`0x56D` from its `map03` entries alone otherwise skipped the challenge. A chain of arcs (two or more on the `0xF8` channel, the
stepping stones) that lowers its own hold again is a crossing, not a beat
retail skipped; a stair band (`dohaty` P2[3..8]) or a single-arc ledge
(`jouind` P2[0], P2[6..9]) with the same hold stays skipped, since walking
one strands the hand on the far side. And a flag the record hands to the
scene it changes to, whose entry script clears it, is no latch (`concnow`
P2[18] raises `0x423` for `conc2`). A
boss stager is skipped on the same evidence: its own record
sets a flag the next anchor lacks and no record of the scene clears, so
retail never fought there (`town0b` P1[36], a loss-allowed fight, raises
`0x5C0` before its `3E FF 03`). A walk-on band that stages a fight is held
to it too, counting the sequel the entry script spawns on the band's
pending flag after the fight: `deene` P2[18] raises `0x6B5` before a
64800 HP fight, and P2[19], which P1[0] spawns on it, raises the `0x6B6`
no later anchor carries.

## Fights and talk-carried hops

A talk or walk-on beat whose record ends on `3E FF` has committed a fight
that starts only after the record is gone, so the beat is fought before the
next one runs: what the story does next often hangs on the post-battle
return, where the scene system script re-runs and spawns the next record
(`chitei2` P2[13] stages the Jette fight; the return spawns P2[14], which
raises the `0x6D1` behind the `map03` hand-off setting `0x4C8`). A beat that
has already reached the milestone it is played for stops short of its fight
(`chitei2` P2[11] sets `0x470`, then stages a battle).

A hop no walk-on band carries is tried by talking to an NPC whose record, or
a record it spawns, names the destination in a `0x3F` or spawns the record
whose FMV hands off to it (`town01` P1[40] spawns P2[25], the mist-night
movie). Battles are fought with the pad ([how fights are played](fights.md)).

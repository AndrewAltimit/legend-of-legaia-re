# Kernel differential findings: the mutation sample

Part of [the retail kernel differential](../retail-kernel-differential.md): how a mutation sample
finds arms that no test compares, which arms it led to, and what the added comparisons showed.

## Method

Branch coverage says that a test ran a direction. It does not say that a comparison would notice
if the direction were wrong. The sample changes one checked arm at a time and runs the suite; a
change that no test reports marks an arm that is run and not compared ([checked
arms](coverage.md#checked-arms)). A test is then added or widened for that arm.

Three kinds of widening recur:

| Widening | Where it applies |
|---|---|
| A second context with a seeded actor table (`field_calls`) | Arms that branch on an actor lookup, a player target, or a flag that only gates a call into the executable |
| Calls logged that the test had stubbed | The move projectile's afterimage and `MoveImage`, the tile board's model draws, the save screen's centring drawer |
| Compared call by call, not only at the states where a routine rests | The dialog pager's frames between two boxes |

Some unreported changes are equivalent mutants, where the changed routine computes the same
result. PROT 0925 has two: arm 1's party hide repeats arm 0's on the same seats (`0x801F6CC4`),
and without the spacing push's self-pair skip (`0x801F77C4`) a seat would be pushed against itself
and stored back unmoved.

## Differences found

The arms that the sample led to, with the page that describes each rule:

| Arm | Page |
|---|---|
| Field VM ops `35`, `43 02`, `4C 51` and the acquiring ops | [field](findings-field-menu.md#instruction-sweep) |
| Page keys of the list-order page, arrows of the Magic page | [menus](findings-screens.md#status-pages) |
| Header and page triangles of the list kernel | [menus](findings-screens.md#list-kernel) |
| Save-panel slide and the save confirm's centring | [saves](findings-late.md#save-screen) |
| Frames of the dialog pager between two boxes | [text](findings-late.md#dialog-pager) |
| Hook banner's timer, event tiles of the tile board | [minigames](findings-minigames.md) |
| Genocidal Cannon's rate store, effect-script terminators | [casts and effects](findings-battle-arms.md) |
| Chips and AP plate on entering the target cursor, the Done band's audio duck and combo cluster, the whole turn picker, the setup states' orbit | [battle](findings-battle.md) |
| Cast camera case `7`, the cue drainer's stream gate | [cameras and cues](findings-cues.md) |
| Closing a sound source | [sound](findings-frameless.md#closing-a-sound-source) |

## Arms that agree

These arms were not compared before the sample and agree with the port:

- the list spawns' CLUT copies and the streak loop of the move projectile
- the shop buy list's cancel and waiting verdicts
- the Baka round state machine's result banners and round clock
- the launch tails' clone loops on an empty log
- the logo sequencer's hand-off on both entry-word routes
- the floor part's pad jolt, the bystander sweep's swing re-seed and track coin, the per-art
  camera's gates, and the Mystic Shield arm with no shield up

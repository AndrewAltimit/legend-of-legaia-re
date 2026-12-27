# Kernel differential findings: the mutation sample

Part of [the retail kernel differential](../retail-kernel-differential.md): how a mutation sample
finds arms that no test compares, which arms it led to, and what the added comparisons showed.

## Method

Branch coverage shows that a test ran one direction of a branch, but not that a comparison would
notice an error there. To test this, one checked arm of a sample is changed at a time and the
suite is run. If no test reports the change, the arm is run but not compared ([checked
arms](coverage.md#checked-arms)). A test is then added or widened for that arm.

Tests are widened in three ways:

| Change to the test | Where it applies |
|---|---|
| A second context with a seeded actor table (`field_calls`) | Arms that branch on an actor lookup, a player target, or a flag that only decides about a call into the executable |
| Calls are logged that the test had stubbed | The move projectile's afterimage and `MoveImage`, the tile board's model draws, the save screen's centring drawer |
| The comparison is made on every call, not only when a routine is at rest | The dialog pager's frames between two boxes |

Some unreported changes make no difference to the result (*equivalent mutants*). PROT 0925 has
two: arm 1's party hide repeats arm 0's on the same seats (`0x801F6CC4`), and without the spacing
push's self-pair skip (`0x801F77C4`) a seat would be pushed against itself and stored back
unmoved.

## Differences found

The sample led to differences in these arms. The second column links to the description of each
rule:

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
- the logo sequencer's change to the next mode for both values of the entry word
- the floor part's pad jolt, the bystander sweep's new swing seed and track coin,
  the per-art camera's gates, and the Mystic Shield arm without a shield

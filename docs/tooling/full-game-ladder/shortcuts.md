# Full-game ladder: shortcuts

Part of [the full-game ladder](../full-game-ladder.md): the shortcuts the ladder takes and why each is safe.

A **shortcut** is a world write the pad hand makes that a player can make only
through the pad: a placement beside a prop, a facing set by hand, a teleport
back to where the player stood, an option set without its screen. Each is a
place where a defect only the hosts can show could hide. Each one is
named and counted (`full_game_ladder/shortcuts.rs`), and part C prints the
tally per stretch and for the run:

```text
[shortcuts] 2 use(s): examine_face=1 examine_seat=1
```

The tally is a ratchet. The baseline holds one row per prop mode and stream,
`[shortcuts.placed.default]`, `[shortcuts.walked.seed_15]` and so on, and part
C fails when a category rises above its row (a category the row does not name
stands at zero). The row is asserted only in the measured configuration: a run
under `LEGAIA_FGL_NO_SHORTCUTS`, the retail decode or options, the opening
skipped, NPCs walked through or the lead-in heal off keeps no ratchet. Only the pad hand counts;
the seated tier places the player by definition.

| Name | What it stands for |
|---|---|
| `examine_seat`, `examine_face` | An examined prop with no seat the walk reaches: the player is placed on a seat and turned to it. |
| `touch_seat` | A touched prop with no side the walk reaches: the player is placed beside it. |
| `examine_far`, `touch_far` | A prop whose seats all lie beyond sixteen tiles of rolling path (cells in an encounter region with a rate and a formation range), placed as above, for a lone member or a party saving for a boss ahead (a lone member across `dolk`, `taiku`'s far rooms before Zora). Any other party walks. |
| `box_face` | A placed box talk (`talk_from_box`) whose facing was set by hand, where no pad lean from any of the box's stands opened the talk. |
| `restore_xz` | The player put back where it stood after a placed interaction, or after a box lean that its pad step back did not return. A give-back to where the player already stands moves nobody and is not counted. |
| `run_switch` | The Field Move switch, where the pause menu's Options screen did not take it. |
| `door_object_seat`, `hop_seat` | The seated tier's door placements, should the pad hand ever reach them. |
| `prologue_skip` | The opening skipped on the hosts' hand-off (`LEGAIA_FGL_SKIP_OPENING=1` only). |
| `gate_order` | A press the pause menu or the naming prompt took while a card or a crawl held the field's pad. |

The pad hand plays examines, touches and box talks on the pad (walked props,
the measured configuration; `LEGAIA_FGL_PAD_PROPS=0` places the player
instead): the hand walks to each seat in the seated tier's order of sides, leans in
until the probe lands, turns to an interact-class door before its tap, and
places the player only where no seat is in reach (for a lone member, or a
party saving for a boss, within sixteen tiles of rolling path, save that a
party of two or more walks to a door or a lift however far it stands). An
examine whose walk ran into its target has been played: the walk taps Cross
against an interact-class object, and `vell`'s Bridge Grass, grown by the
Fertilizer that tap asks for, answers no lean after, so its seats are not
placed. A box talk's lean that
leaves the box by a few units steps back on the pad toward where it stood,
pressing on any axis it is off by at all, past the walk's own 16-unit
dead zone (the `rayman` gate guards' and `doman` intercom's leans).
A box lean presses straight at the speaker unless it is a probe reach (64
units) or more off on the other axis: the facing probe stands 64 ahead and
the speaker answers within 72 of its centre, so the straight lean lands,
while a diagonal one walks the player along the other axis too. `rayman`'s
gate guard P1[46] stands at z 9536, the first unit of its box row, and the
diagonal lean from z 9556 left the row the step before the probe reached
the guard, from every stand. An examine lean presses diagonally at the prop,
and where that leaves the probe short it leans along each axis alone, the
longer leg first, as a player squares up: a diagonal press slides along the
first body it meets and stops there. `dolk2`'s prop at (91, 81), leaned on
from (93, 81), has the solid prop at (93, 82) beside the seat, and the
diagonal lean stops at (11918, 10418), out of the probe's reach; a lean due
west from the seat reaches it. A box talk a pad lean has opened is played,
flag or no flag: spoken to again after its password is given, `doman`'s
intercom only replays the same conversation. A
box stand reached on the step that rolls an encounter is leaned on only
once the fight is over: the encounter session holds the player on its way
into the fight and back out of it while the field mode stays up, so a lean
under either hold moves nobody (`jouinc` P1[9]'s stand rolls on some
streams). A
prop whose beat was played from placed seats alone and moved no flag is not
placed again until some flag moves: `retona`'s prop at (64, 79), ringed by
walk-on bands that carry the walker back, gives nothing until the boss on
that ring has raised `0x355` / `0x356`, flags its record does not test. Walked, a prop answers
by the side it is reached from and by the fights met on the way, so the
run's story branches part from the placed run's: `stone`'s statues turn to face their examiner, and
`dolk`'s Lightning Gate rooms, which retail's player left alone, are a long
walk across a rolling castle.

The fallbacks left in the walked run are the placements whose walk reaches
no seat. Most `examine_far` placements are
`stone`'s statues, `taiku`'s and `dolk`'s rooms beyond sixteen tiles of
rolling path. A seat counts as in reach only when the plan the walk would
make ends on it, or within the slack a walk presses on through: a plan to a
goal outside the walker's component comes back as the route to its nearest
cell, and a seat in another component is counted `examine_seat` /
`touch_seat` and not walked.

A prop whose seat walks a script on the way carried off is refused, not
placed (`[refused]` under `LEGAIA_FGL_SHORTCUT_SITES=1`): the walk to it is
what set the prop or its band going, so a placement plays a beat the walk
already played, from a seat no player stands on. `town0b`'s house door at
(31..33, 81) opens on the walk and its exit band sets the walker back out at
(32, 83); `balden`'s lift at (97, 9), walked to from its own side, rides to
(29, 16). The refusal counts as a placement for the dry-placement memo, so the
beats pass does not walk the same seats again until a flag moves.
`LEGAIA_FGL_PLACE_UNWALKABLE=1` places them again, as a probe that keeps no
ratchet.

A prop whose every seat lies in a walk component the player's does not join
waits for the party to stand in it, and is refused, not placed: a door (a
touch that moves the player) for any party, any other prop for a full party.
Placed, the party would cross by a teleport no player makes. In both scenes
where this bites the walls are not what parts the components. `town0b`'s door
object 194 at (17, 29) stands outside the house the elder's talk P1[37]
leaves Vahn in, whose doorway the villagers crowd (bodies on (31..33, 84) and
(32, 85)), so it waits until he is back outside, and the house's own door, at
(31..33, 81), waits with it. `bylon` P0[31]
at (34, 38) is the hall door back from West Voz, which seats the player in
the hall (`A3 F8 17 73`): it is reached from the West Voz side, not from the
hall the beats pass offered it in. `bylon`'s (90, 70), offered while the
party stands on the west side, is refused as well, and the crossing to West
Voz needs neither.

Three walks are played or waited out rather than placed:

- **An encounter on the last step.** A seat reached on the step that rolls a fight, or a lean that rolls one, is leaned on
  again once the fight is over (`fight_rolled_encounter`, as for a box stand; `korb3`'s stone at (46, 23)). A lean stops on
  the step its battle opens on, so a fight already up counts as rolled: read as none, `nilboa`'s Shield Control Panel at
  (37, 68) was given up from the battle's player position and its `0x458` was never set.
- **A door past its own band.** A door whose every side is out of reach, one of them past a band that leaves the scene, is
  refused for a lone member too: the band is the way through, not the door (`town0b`'s house door).
- **A way somebody keeps shut.** A walk that stalls on a talk that changes nothing refuses the placement, and the prop is
  walked to once the way is open: `bylon`'s guard P1[33] holds the gate to West Voz, and the switch past it at (55, 43),
  until Zopu gives leave.

A lone member is still placed, as at a far seat: `dolk`'s Lightning Gate
switches at (12, 8) and (17, 12), which raise `0x276` and `0x26E`, are
played that way, and refusing them is not yet possible. The castle's rooms are separate map regions joined
by kind-0 teleports, and a gate opens on a `31 00` behind its key flag,
which the planner already follows: P0[15] at (17, 120) runs it once `0x270`
is up, and its examine raises `0x270` (taking the key) only once the switch
flag `0x26B` is. The pair's room is entered only by a one-way teleport,
(70, 122) to (14, 5), from a hall the walker's component joins only past the
gates. With the gates up (`0x270..0x272`, from a seeded `rim_elm_restored`
segment) the planner reaches all three seats, (17, 11), (11, 8) and (13, 8),
so nothing in the engine's walls or gates keeps the room shut: the beats
pass plays the pair while the gates are still down, as the first props it
comes to, and places them across components. Retail's anchors through
`rim_elm_restored` carry neither the switches' flags nor the gates', so a
player there has left them alone; without the pair, part B's
`rim_elm_restored -> ravine` walk back across `dolk` goes a way the lone,
221-HP Vahn the segment is seeded with does not survive.

A walk-on whose walk stalls is re-armed for the next round whose flags
differ: Uru Mais's hop to `urudre1` sits at the end of a chain of story
gates read off the field scripts (`uru` P2[28] under `0x379` from `doman`
P1[15], past the intercom P1[18]'s password `0x36E`, given for `koin2`
P1[19]'s `0x36D`, which stands under `0x403` from `map03` P2[11] after
`korb3`'s band P2[2] raises `0x41D`), and a walked maze can stall once on
the way to P2[2]. The `0x21B`..`0x21D` that part a walked run from a placed
one in `town01` are `P1[32]`'s talk counter (one set per conversation), not
a branch.

`LEGAIA_FGL_NO_SHORTCUTS=1` refuses every fallback placement (and keeps the
props walked): a stretch is then played on the pad alone, and a
stall it shows is a candidate defect of the #653 class, to be reproduced
through `claim_tick` and fixed in the engine.

The hand keeps some writes on purpose, each marked `Harness` in the code: the
rand stream's deals, a reload from the engine's own save (the game-over hold,
the title and the card screen are not played), a segment's seed from retail's
save, the movie skip, and the shop screen, which the hand steps with the same
`MenuRuntime` calls both hosts make.

The ladder plays what players play. Each session it opens takes the hosts'
default options (`BootSession::apply_option_knobs`, which both hosts push every
tick; precise movement is on among them) and the players' CD timing
(`legaia_engine_session::native::play_cd_timing`: console pacing in the field
and in battle). `LEGAIA_FGL_RETAIL_DECODE=1` walks retail's quantised direction
decode instead, and `LEGAIA_FGL_PIN_RETAIL=1` pins the options' retail values
as well as the fidelity toggles.

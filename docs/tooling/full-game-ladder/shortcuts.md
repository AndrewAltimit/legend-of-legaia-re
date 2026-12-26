# Full-game ladder: shortcuts

Part of [the full-game ladder](../full-game-ladder.md): what the hand does without the pad, and
how it is counted.

A **shortcut** is a direct change of the world by the pad hand, where a player would have to
use the pad: a
placement beside a prop, a facing set by hand, a teleport back to where the player stood, an
option set without its screen. Any of them could hide a defect that only the hosts show, so each
is named and counted (`full_game_ladder/shortcuts.rs`), and part C prints the tally per stretch
and for the run:

```text
[shortcuts] 2 use(s): examine_face=1 examine_seat=1
```

Every walked row in the baseline is zero: the default stream and seeds 3 to 16 each reach the
credits with no shortcut use, so part C plays the whole game on the pad alone and fails on the
first placement any change brings back. A run may still reload its own save after a lost fight;
reloads are counted apart from shortcuts and appear in the headline line.

## The tally and its baseline

The baseline holds one row per prop mode and stream (`[shortcuts.placed.default]`,
`[shortcuts.walked.seed_15]` and so on), and part C fails when a category rises above its row. A
category that the row does not name counts as zero. The row is asserted only in the measured
configuration: a run under `LEGAIA_FGL_NO_SHORTCUTS`, the retail decode or options, the opening
skipped, NPCs walked through or the lead-in heal off is not checked. Only the pad hand counts,
because the seated tier places the player by definition.

| Name | What it stands for |
|---|---|
| `examine_seat`, `examine_face` | An examined prop with no seat the walk reaches: the player is placed on a seat and turned to it. |
| `touch_seat` | A touched prop with no side the walk reaches: the player is placed beside it. |
| `examine_far`, `touch_far` | A prop whose seats all lie beyond sixteen tiles of rolling path (cells in an encounter region with a rate and a formation range), placed as above, where the walk is unsafe. See [far props](#far-props). |
| `box_face` | A placed box talk (`talk_from_box`) whose facing was set by hand, where no pad lean from any of the box's stands opened the talk. |
| `restore_xz` | The player put back where it stood after a placed interaction, or after a box lean that its pad step back did not return. A give-back to where the player already stands moves nobody and is not counted. |
| `run_switch` | The Field Move switch, where the pause menu's Options screen did not take it. |
| `door_object_seat`, `hop_seat` | The seated tier's door placements, should the pad hand ever reach them. |
| `prologue_skip` | The opening skipped on the hosts' hand-off (`LEGAIA_FGL_SKIP_OPENING=1` only). |
| `gate_order` | A press the pause menu or the naming prompt took while a card or a crawl held the field's pad. |

## Props on the pad

The pad hand plays examines, touches and box talks on the pad. (`LEGAIA_FGL_PAD_PROPS=0` places
the player instead.) It walks to each seat in the seated tier's order of sides, leans in until the
probe lands, turns to an interact-class door before its tap, and places the player only where no
seat is in reach ([in part C only as a last resort](#when-the-player-is-placed)). A walked prop answers by the side from which it is reached and by the fights met
on the way, so the story branches of this run differ from a placed run's: `stone`'s statues turn
to face their examiner, and `dolk`'s Lightning Gate rooms, which retail's player left alone, are a
long walk across a rolling castle.

### Leaning

| Case | Press |
|---|---|
| box talk | straight at the speaker, unless it is a probe reach (64 units) or more off on the other axis. The facing probe stands 64 ahead and the speaker answers within 72 of its centre, so the straight lean lands, while a diagonal one walks the player along the other axis too. `rayman`'s gate guard P1[46] stands at z 9536, the first unit of its box row, and the diagonal lean from z 9556 left the row the step before the probe reached the guard, from every stand |
| examine | diagonally at the prop, and where that leaves the probe short, along each axis alone, the longer leg first. A diagonal press slides along the first body that it meets and stops there. `dolk2`'s prop at (91, 81), leaned on from (93, 81), has the solid prop at (93, 82) beside the seat. The diagonal lean stops at (11918, 10418), out of the probe's reach; a lean due west from the seat reaches it |
| a lean that leaves its box by a few units | steps back on the pad toward where it stood, pressing on any axis that it is off by at all, past the walk's own 16-unit dead zone (the `rayman` gate guards' and `doman` intercom's leans) |

### When a prop counts as played

- An examine whose walk ran into its target: the walk taps Cross against an interact-class object.
  `vell`'s Bridge Grass, grown by the Fertilizer that the tap asks for, answers no lean after, so
  its seats are not placed.
- A box talk that a pad lean has opened, whether or not it raised a flag. Spoken to again after
  its password is given, `doman`'s intercom only replays the same conversation.
- A prop whose beat was played from placed seats alone and moved no flag is not placed again until
  some flag moves. `retona`'s prop at (64, 79) is ringed by walk-on bands that carry the walker
  back, and gives nothing until the boss on that ring has raised `0x355` / `0x356`, flags that its
  record does not test.

### Encounters during a lean

- The encounter session holds the player on its way into the fight and back out of it while the
  field mode stays up, so a lean during either hold moves nobody. A stand or seat reached on the
  step that rolls a fight, or a lean that rolls one, is leaned on again once the fight is over
  (`fight_rolled_encounter`; `jouinc` P1[9]'s stand rolls on some streams, and `korb3`'s stone at
  (46, 23)).
- A lean stops on the step on which its battle opens, so a fight that is already up counts as
  rolled. Otherwise `nilboa`'s Shield Control Panel at (37, 68) would be given up from the
  battle's player position and its `0x458` never set.

## When the player is placed

Part C plays every stretch on the pad alone first. It places nobody at an examine or a touch:
a prop that it cannot walk to is refused, and waits for a round whose flags lead to a seat the
walk takes. Only a stretch that then stalls is played again, from its milestone's save, with
placements allowed, and each placement on that pass counts (`LAST_RESORT`, a reload the
headline counts). Part B places as it always has, because its segments start from retail's
anchors and not from a run that walked there.

On the default stream no stretch takes the last resort: every prop is walked, the run's tally
is zero, and its headline counts no reload. The same run under `LEGAIA_FGL_NO_SHORTCUTS` is
identical, milestone for milestone, to the credits.

### Seats out of reach

A seat is in reach only when the plan that the walk would make ends on it, or within the slack
through which a walk presses on. A plan to a goal outside the walker's component comes back as the
route to its nearest cell, so a seat in another component is not walked. In part C the prop is
refused; in part B, and on a stretch's last resort, it is placed (`examine_seat` / `touch_seat`).

A prop refused for want of a walkable seat is tried again once any flag has moved and one of
its seats plans as reachable (at most twice a pass, and straight after a walk-on band moves the
party), and whenever a crossing's beats play it: what kept it out of reach is the gates and doors that other props
open, which its own record does not test. A crossing's prop pass repeats while it raises a flag
not seen up before.

<a id="far-props"></a>

### Far props

A prop whose seats all lie more than sixteen tiles of rolling path away is walked unless the
walk is unsafe. In part C it is unsafe only for a lone member below the anchors' level for the
stretch (`pad_training::below_target`), and never for a member of a split party, who walks
alone by the story's design. In part B, and on a last-resort pass, a lone member or a party
saving for a boss is placed, as before. Two props on the way on stand that far:

- `korb3`'s gate stone at (37, 18), which raises `0x41B`, walked by a party saving for the boss
  on the band ring;
- split `nilboa`'s prop at (47, 112), which raises `0x475`, walked by the member on the north
  side.

### The Lightning Gate keys

`dolk`'s Lightning Gates open on four keys from four cases (P0[19..22], raising `0x26B..0x26E`),
each inserted at its gate (P0[15..18], `0x270..0x273`), and a switch at (12, 8) raises `0x276`.
The fourth case, at (17, 12), and the switch stand in a room entered only by a one-way teleport,
(70, 122) to (14, 5), from a hall that the walker's component joins only past the first three
gates. Retail's `rim_elm_restored` anchor carries none of these flags, and its `ravine` anchor
carries all of them, so a player takes them on the way back to the ravine.

Part C does the same. On the first visit, Vahn alone at level 2 is below the anchors' level and
the cases are far or unreachable, so all four are refused. On the stretch to the ravine he
trains to level 11 and walks them on the crossing: the three cases and their gates, then,
re-armed once the gates are up, the switch and the fourth case. Part B still places the switch
and the fourth case, because its segment starts from retail's anchor with a 221-HP Vahn who does
not survive the other route across the castle.

### A split party

A prop that the leader of a split party cannot walk to is tried by the next member: the hand
presses Square, as a player hands control on, up to twice. In split `nilboa`, the member left
at the tunnel entrance (71, 57) is turned back from (47, 112) by the band P2[5] ("go back
outside?", No, a step back), and the member on the north side walks there.

A fight won on the walk to a seat is not the prop's beat. Every won random fight leaves `0x035`
up, and a walk that won one before its band turned it back once read as a played beat, so the
leader was never handed on (seed 6). The examine and the hand-off compare flags without it.

### Zora's floating castle

`taiku`'s props at (82, 50), (97, 23), (69, 46) and (73, 46) are the levers P0[14], P0[7], P0[2]
and P0[11], each a Yes / No picker. They raise `0x389`, `0x38C`, `0x386` and `0x385`; with both
`0x385` and `0x386` up, P0[2] and P0[11] raise `0x508` and open the door to the Throne Room.
Retail's `zora_castle` anchor carries all of them. The pad hand plays them in this order:

1. The walk toward (69, 46) runs down the corridor at x 116, where the walk-on P2[4] at
   (116, 35) raises `0x384` and `0x53B` and paints the corridor shut at z 37, 45 and 53
   (`4C 71`).
2. The walk-on P2[2] at (84, 48) carries the party into the room of the lever P0[14], which
   clears `0x384`. A refused prop is played again once flags have moved and a seat plans as
   reachable, at most twice a pass, and also straight after a walk-on band moves the party, so
   the lever is pulled before P2[19] carries the party out again.
3. With `0x53B` up and `0x384` clear, a touch opens each shutter (P0[9], P0[12], P0[13]: a
   `4C 70` wall clear reachable under the live flags). The continuous run plays such a live wall
   opener as a beat.
4. The corridor's far end is the teleport (116, 61) to (101, 44), into the rooms that lead to
   the funnel room and through (76, 17) to the levers' room. The levers refused earlier are
   played again from there.

## When a placement is refused

A refused placement is listed as `[refused]` under `LEGAIA_FGL_SHORTCUT_SITES=1`. It counts as a
placement for the dry-placement memo, so the beats pass does not walk the same seats again until a
flag moves. `LEGAIA_FGL_PLACE_UNWALKABLE=1` places them again, as a probe that keeps no ratchet.

| Case | Why | Examples |
|---|---|---|
| a script on the way carried the walk off | The walk itself set the prop or its band going, so a placement would play the beat again, from a seat where no player stands | `town0b`'s house door at (31..33, 81) opens on the walk and its exit band sets the walker back out at (32, 83); `balden`'s lift at (97, 9), walked to from its own side, rides to (29, 16) |
| every seat is in a walk component that the player's does not join | The party would cross by a teleport that no player makes. Part C refuses any prop so; part B a door (a touch that moves the player) for any party, and any other prop for a full party | [below](#props-in-another-component) |
| a door whose every side is out of reach, one of them past a band that leaves the scene | The band is the way through, and not the door. A lone member is refused too | `town0b`'s house door |
| the walk stalls on a talk that changes nothing | Somebody keeps the way shut; the prop is walked to once it is open | `bylon`'s guard P1[33] holds the gate to West Voz, and the switch past it at (55, 43), until Zopu gives leave |

<a id="props-in-another-component"></a>

### Props in another component

The walls are not what separates the components in the two scenes where this happens.

- `town0b`'s door object 194 at (17, 29) is outside the house in which the elder's talk P1[37]
  leaves Vahn. The villagers crowd the doorway (bodies on (31..33, 84) and (32, 85)), so it waits
  until he is back outside, and so does the house's own door, at (31..33, 81).
- `bylon` P0[31] at (34, 38) is the hall door back from West Voz, which seats the player in the
  hall (`A3 F8 17 73`). It is reached from the West Voz side, not from the hall in which the beats
  pass offers it. `bylon`'s (90, 70), offered while the party is on the west side, is refused as
  well, and the crossing to West Voz needs neither.

### Walk-ons that stall

A walk-on whose walk stalls is tried again in the next round whose flags differ. Uru Mais's hop to
`urudre1`, for example, is at the end of a chain of story gates read from the field scripts, and a
walked maze can stall once on the way to `korb3`'s P2[2]:

| Step | Raises |
|---|---|
| `korb3`'s band P2[2] | `0x41D` |
| `map03` P2[11], after it | `0x403` |
| `koin2` P1[19], under `0x403` | `0x36D` |
| the intercom `doman` P1[18], whose password is given for `0x36D` | `0x36E` |
| `doman` P1[15] | `0x379` |
| `uru` P2[28], under `0x379` | the hop |

The band P2[2] waits on the switches' `0x41B` and `0x41C` (and `kor5`'s `0x436`). The switch at
(37, 18) stands in the corridor above the gates at x 35 and x 39, which the stones at (33, 22)
and (35, 34) open (`0x43F`, `0x440`) and the bands P2[6] at (36, 20) and P2[8] at (38, 20) shut
again. With the x 39 gate shut, a plan from (47, 31) to the switch's seats ends at (40, 19),
the notch beside the gate, six tiles short: inside the slack through which a walk presses on,
so the walk set out and stalled against the gate, and the stretch reloaded twice before its
last resort placed the switch. The engine's walls stand as the scripts paint them; the
planner's own grid shows the gate shut. In the continuous run:

- a plan that stops more than a tile short is no way, both for a prop's seat and for a walk,
  when a shut gate of the scene's maze stands beside its end or a wall stands on the straight
  line from its end to the goal (the goal's own tile left out, for a door in its wall). The
  stone at (35, 34) is examined from (34, 34), and a plan from the pocket at (31, 34), west of
  the wall block between them, ends where it starts, three tiles short;
- in a scene with a gate maze, a prop pass whose prop moved flags plays the props it refused
  again at once, when a seat now plans as reachable, so the switch is walked to while the gate
  the stone at (35, 34) has just opened stands open (outside a maze the order of a pass stays
  as it was: in `dolk` the replay put a Lightning Gate before the case whose key it takes);
- before the hand leaves a scene, it goes back for every band that carries story (by the test
  its own pass makes) and that is live, or whose gates only the scene's stones hold shut; the
  gate maze (`gates.rs`) presses the stones on the way. A band that leaves the scene is left
  out. P2[2] can turn live only after the pass has stopped trying it, when the switch at
  (37, 18) is the last prop the pass walks to.

Before these, the stretch reached `usha_research` on some streams without the band, by the
hop to `korb2`, and the chain stopped at the hop to `urudre1` (seed 10, and the default stream
under several re-deals).

The flags `0x21B`..`0x21D`, which differ between a walked run and a placed one in `town01`, are
`P1[32]`'s talk counter (one set per conversation), not a branch.

## Playing without shortcuts

`LEGAIA_FGL_NO_SHORTCUTS=1` refuses every fallback placement (and keeps the props walked) and
takes no last resort, so the run is played on the pad alone and a stall is its result. A stall
that it shows may be a defect of the kind in #653. Reproduce it through `claim_tick` and fix it
in the engine. On the default stream it plays the same run as the default, frame for frame,
and reaches the credits (35 of 35).

## Writes that are not counted

The hand makes some writes deliberately, each marked `Harness` in the code:

- the rand stream's seeds;
- a reload from the engine's own save (the game-over hold, the title and the card screen are not
  played);
- a segment's seed from retail's save;
- the movie skip;
- the shop screen, which the hand steps with the same `MenuRuntime` calls as both hosts.

## Options

Each session takes the hosts' default options (`BootSession::apply_option_knobs`, which both hosts
push every tick; precise movement is on among them) and the players' CD timing
(`legaia_engine_session::native::play_cd_timing`: console pacing in the field and in battle).
`LEGAIA_FGL_RETAIL_DECODE=1` walks retail's quantised direction decode instead, and
`LEGAIA_FGL_PIN_RETAIL=1` pins the options' retail values as well as the fidelity toggles.

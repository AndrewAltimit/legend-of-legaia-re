# Full-game ladder: shortcuts

Part of [the full-game ladder](../full-game-ladder.md): what the hand does without the pad, and
how it is counted.

A **shortcut** is a world write by the pad hand that a player can make only through the pad: a
placement beside a prop, a facing set by hand, a teleport back to where the player stood, an
option set without its screen. Any of them could hide a defect that only the hosts show, so each
is named and counted (`full_game_ladder/shortcuts.rs`), and part C prints the tally per stretch
and for the run:

```text
[shortcuts] 2 use(s): examine_face=1 examine_seat=1
```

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
| `examine_far`, `touch_far` | A prop whose seats all lie beyond sixteen tiles of rolling path (cells in an encounter region with a rate and a formation range), placed as above, for a lone member or a party saving for a boss ahead (a lone member across `dolk`, `taiku`'s far rooms before Zora). See [far props](#far-props). |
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
seat is in reach. A walked prop answers by the side from which it is reached and by the fights met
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

### Seats out of reach

A seat is in reach only when the plan that the walk would make ends on it, or within the slack
through which a walk presses on. A plan to a goal outside the walker's component comes back as the
route to its nearest cell, so a seat in another component is counted `examine_seat` / `touch_seat`
and not walked.

<a id="far-props"></a>

### Far props

A lone member, or a party saving for a boss, is placed at a prop whose seats are all more than
sixteen tiles of rolling path away. Most `examine_far` placements are `stone`'s statues and
`taiku`'s and `dolk`'s rooms. Any other party walks, and a party of two or more walks to a door or
a lift however far it is.

### The Lightning Gate switches

`dolk`'s Lightning Gate switches at (12, 8) and (17, 12), which raise `0x276` and `0x26E`, are
placed for a lone member, across components. The castle's rooms are separate map regions joined by
kind-0 teleports, and a gate opens on a `31 00` behind its key flag, which the planner follows:
P0[15] at (17, 120) runs it once `0x270` is up, and its examine raises `0x270` (taking the key)
only once the switch flag `0x26B` is. The pair's room is entered only by a one-way teleport, (70,
122) to (14, 5), from a hall that the walker's component joins only past the gates.

Nothing in the engine's walls or gates keeps the room shut. With the gates up (`0x270..0x272`,
from a seeded `rim_elm_restored` segment) the planner reaches all three seats, (17, 11), (11, 8)
and (13, 8). The beats pass plays the pair while the gates are still down, because they are the
first props that it comes to.

They cannot be refused yet. Retail's anchors through `rim_elm_restored` carry neither the
switches' flags nor the gates', so a player there has left them alone. Without the pair, part B's
`rim_elm_restored -> ravine` walk back across `dolk` takes a route that the lone, 221-HP Vahn of
the segment does not survive.

## When a placement is refused

A refused placement is listed as `[refused]` under `LEGAIA_FGL_SHORTCUT_SITES=1`. It counts as a
placement for the dry-placement memo, so the beats pass does not walk the same seats again until a
flag moves. `LEGAIA_FGL_PLACE_UNWALKABLE=1` places them again, as a probe that keeps no ratchet.

| Case | Why | Examples |
|---|---|---|
| a script on the way carried the walk off | The walk itself set the prop or its band going, so a placement would play the beat again, from a seat where no player stands | `town0b`'s house door at (31..33, 81) opens on the walk and its exit band sets the walker back out at (32, 83); `balden`'s lift at (97, 9), walked to from its own side, rides to (29, 16) |
| every seat is in a walk component that the player's does not join | The party would cross by a teleport that no player makes. This applies to a door (a touch that moves the player) for any party, and to any other prop for a full party | [below](#props-in-another-component) |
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

The flags `0x21B`..`0x21D`, which differ between a walked run and a placed one in `town01`, are
`P1[32]`'s talk counter (one set per conversation), not a branch.

## Playing without shortcuts

`LEGAIA_FGL_NO_SHORTCUTS=1` refuses every fallback placement (and keeps the props walked), so a
stretch is played on the pad alone. A stall that it shows may be a defect of the kind in #653.
Reproduce it through `claim_tick` and fix it in the engine.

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

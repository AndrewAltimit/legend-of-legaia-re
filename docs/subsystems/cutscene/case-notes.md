# Cutscene: case notes

Part of [cutscenes](../cutscene.md): measurements of individual scenes, animations and recordings that
support the general rules. The site's
[case-notes page](../../../site/_content/subsystems/cutscene-case-notes.html) describes the same cases and
adds the walk-out animation's clip sequence and the intro skip's timeline.

## Index

| Case | Behaviour | Page |
|---|---|---|
| Opening's Rim Elm glide, Nilboa's glide in Nivora | A wait on a glide completes one frame after the mover's last step | [timeline in the port](timeline-port.md#the-glide-wait-releases-a-pass-after-the-movers-last-step) |
| Soren's camp and Kor Out vignettes | A finished mover stays linked for one more frame | [timeline in the port](timeline-port.md#a-dead-mover-is-still-linked-for-a-frame) |
| Soren vignette | An arc on a placement does not hold the record | [timeline in the port](timeline-port.md#an-arc-on-a-placement-does-not-halt-the-record) |
| Nivora ravine | The mode switch holds the record until the CD drive is idle | [timeline in the port](timeline-port.md#what-the-mode-switch-waits-on) |
| Voice lines in `garmel`, inn stay in `retock` | Frames under a voice clip take longer | [record pacing](record-pacing.md#a-loaded-frames-span) |
| "It was the Seru." caption | The caption is an image drawn by move-VM parts | [narration](narration.md#the-it-was-the-seru-caption-is-an-image) |
| Arrival in `izumi` | Smooth camera over a 120-frame glide | [timeline model](timeline-model.md#the-izumi-arrival) |
| Lily in `edlast`, white flash in `eddoman` | A record waits on a morph envelope or an arc | [vignette actors](vignette-actors.md#two-more-spins-hold-the-record) |
| Doors on a seeking drive | Duration of a scene change | [credits hold](credits-hold.md#a-door-on-a-seeking-drive) |

## Rim Elm event order

After the naming, `town01`'s story events run in a fixed order. Each is a partition-2 record gated on
the system flags the previous one raised, so if the port plays them in another order, one of the gates
is wrong.

| Event | Record | Starts on | Raises |
|---|---|---|---|
| The Elder at the Genesis Tree | `P2[3]` | the opening chain's walk-on trigger | `0x225` |
| Mei finds Vahn below the garden gate | `P2[4]` | the walk-on band at `(18..22, 26)` / `(18, 24..25)` | `0x226` |
| The measuring at Vahn's house | `P2[5]` | Vahn's front door, `P0[29]` (`44 5E` while `0x226` is up and `0x227` is not) | `0x227` |
| The hunters' return | `P2[6]` | Tetsu's talk, `P1[10]` (`44 5F` on "Nothing in particular" once `0x20C` is up) | `0x22E` |

`P2[6]` ends by seating Vahn on tile `(92, 62)`, whose walk-on trigger starts `P2[20]`: the Elder
leaves Mei's house, then Val and Nene talk before its door.

Stepping out of the house after the measuring starts nothing. `P2[6]` opens on two gates of its
own, `0x227` and `0x20B` (Tetsu's spar, set as his third answer starts it), and its only spawner
is Tetsu's conversation, gated on `0x20C`. The spar's return raises `0x20C` only when `0x227` is already
up (`72 27 05 00` / `26 04 00` / `52 0C` at `P1[10]` `+0x7FB`), so the event requires a spar
fought after the measuring. The retail state `v0_1_pre_battle_tetsu` stands outside the
house with `0x227` set and `0x22E` clear.

A spar fought before the measuring leaves `0x20B` up and `0x20C` down, and Tetsu's third answer
then only says there is nothing more to learn. Nothing on the disc raises `0x20C` again, so
the party cannot leave Rim Elm in retail. The port's Tetsu spar order fix lets that spar count; see
[`field-sequence-breaks.md`](../../reference/glitches/field-sequence-breaks.md#sparring-with-tetsu-before-the-measuring).

Two of the events depend on specific ops:

- `P2[4]` opens Mei's front door (`P0[1]`) as she walks out and closes it behind her with
  `CC 01 A0 00 05 00` (skip the `JmpRel` while the door's `+0x10` bit 0 is up),
  `CC 01 8C 18 00` (close only once its clip cursor `+0x68` is off zero) and the reverse swing.
  See [`script-vm-menuctrl.md`](../script-vm-menuctrl.md#0x4c-nibble-a---skip-on-a-flag-bit).
- `P2[5]` seats Mei inside with `CC 46 51 62 8E 01 3E`, whose floor re-sample stands her on the
  house floor rather than at the height she had at her own door.

The garden's blackboard (`P1[51]`, the panoramic map) is a conversation that leaves the field view. It
raises the screen tint, waits on the staged mode switch (`4C 53`), seats the player and the
villagers off the map for the overview, and on "Forget it" switches back (`4C 54`) and re-seats
everyone. The conversation waits on both polls; see
[`script-vm-menuctrl.md`](../script-vm-menuctrl.md#0x4c-nibble-0x500x5f---the-five-sub-op-table).
